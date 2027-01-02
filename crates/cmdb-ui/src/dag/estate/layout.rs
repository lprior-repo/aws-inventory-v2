mod forces;

use forces::{force_directed, separate};
use std::collections::{BTreeMap, HashMap};

pub const DOT_RADIUS: f32 = 6.0;
const HUB_GROWTH: f64 = 5.0;
pub const DOT_GAP: f32 = 8.0;
pub const MAX_ESTATE_NODES: usize = 20_000;
pub const SAMPLE_NODES: usize = 12_000;
pub const PADDING: f32 = 36.0;
pub const CAPTION_ROOM: f32 = 22.0;
const LINK: f64 = 54.0;
const PACK_GAP: f64 = 34.0;
const PACK_GRID_THRESHOLD: usize = 32;
const MAX_RINGS: u32 = 20_000;
const MAX_SAMPLES: u32 = 4_096;
const EDGES_PER_BLOCK: usize = 16;
const HIT_CELL_SIZE: f64 = 32.0;
const MAX_HIT_QUERY_CELLS: usize = 4_096;
const ASPECT: f64 = 1.55;
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;
const TAU: f64 = std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstateEdge {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub centre: [f32; 2],
    pub radius: f32,
    pub size: usize,
    pub service: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstateLayout {
    points: Vec<[f32; 2]>,
    radii: Vec<f32>,
    edges: Vec<EstateEdge>,
    offsets: Vec<usize>,
    neighbours: Vec<usize>,
    groups: Vec<Group>,
    connected_groups: usize,
    standalone: usize,
    dropped_nodes: usize,
    dropped_edges: usize,
    pair_checks: usize,
    edge_bounds: Vec<[f32; 4]>,
    hit_grid: HitGrid,
    width: f32,
    height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct HitGrid {
    cells: HashMap<(i32, i32), Vec<usize>>,
    max_radius: f32,
    valid: bool,
}

impl HitGrid {
    fn build(points: &[[f32; 2]], radii: &[f32]) -> Self {
        let mut grid = Self {
            max_radius: 0.0,
            valid: true,
            ..Self::default()
        };
        for (node, point) in points.iter().enumerate() {
            let radius = radii.get(node).map_or(DOT_RADIUS, |radius| *radius);
            if !radius.is_finite() || !point[0].is_finite() || !point[1].is_finite() {
                grid.valid = false;
                grid.cells.clear();
                return grid;
            }
            grid.max_radius = grid.max_radius.max(radius);
            let Some(cell) = hit_cell(point[0], point[1]) else {
                grid.valid = false;
                grid.cells.clear();
                return grid;
            };
            grid.cells.entry(cell).or_default().push(node);
        }
        grid
    }
}

fn hit_cell(x: f32, y: f32) -> Option<(i32, i32)> {
    Some((hit_axis_cell(x)?, hit_axis_cell(y)?))
}

fn hit_axis_cell(value: f32) -> Option<i32> {
    hit_axis_cell_f64(f64::from(value))
}

fn hit_axis_cell_f64(value: f64) -> Option<i32> {
    grid_axis_cell(value, HIT_CELL_SIZE)
}

fn grid_axis_cell(value: f64, cell_size: f64) -> Option<i32> {
    let cell = (value / cell_size).floor();
    if !cell.is_finite() || cell < f64::from(i32::MIN) || cell > f64::from(i32::MAX) {
        return None;
    }
    let magnitude = i64::try_from(whole(cell.abs())).ok()?;
    let signed = if cell.is_sign_negative() {
        magnitude.checked_neg()?
    } else {
        magnitude
    };
    i32::try_from(signed).ok()
}

fn hit_cell_bounds(x: f32, y: f32, reach: f64) -> Option<(i32, i32, i32, i32)> {
    if !reach.is_finite() || reach < 0.0 {
        return None;
    }
    let min_x = hit_axis_cell_f64(f64::from(x) - reach)?;
    let max_x = hit_axis_cell_f64(f64::from(x) + reach)?;
    let min_y = hit_axis_cell_f64(f64::from(y) - reach)?;
    let max_y = hit_axis_cell_f64(f64::from(y) + reach)?;
    let width = usize::try_from(
        i64::from(max_x)
            .checked_sub(i64::from(min_x))?
            .checked_add(1)?,
    )
    .ok()?;
    let height = usize::try_from(
        i64::from(max_y)
            .checked_sub(i64::from(min_y))?
            .checked_add(1)?,
    )
    .ok()?;
    (width.saturating_mul(height) <= MAX_HIT_QUERY_CELLS).then_some((min_x, max_x, min_y, max_y))
}

struct Item {
    members: Vec<usize>,
    local: Vec<[f64; 2]>,
    radius: f64,
    service: Option<usize>,
    checks: usize,
}

pub(super) fn count_f64(value: usize) -> f64 {
    u32::try_from(value).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

fn to_f32(value: f64) -> f32 {
    crate::dag::view::f32_of(value)
}

pub(super) fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn unit(key: &str) -> f64 {
    let bits = u32::try_from(fnv(key.as_bytes()) >> 40).unwrap_or(0);
    f64::from(bits) / f64::from(1_u32 << 24)
}

impl EstateLayout {
    #[must_use]
    pub fn compute(keys: &[&str], service_of: &[usize], edges: &[(usize, usize)]) -> Self {
        Self::compute_bounded(keys, keys.len(), service_of, edges)
    }

    pub(super) fn compute_bounded(
        keys: &[&str],
        total_nodes: usize,
        service_of: &[usize],
        edges: &[(usize, usize)],
    ) -> Self {
        let count = keys.len().min(MAX_ESTATE_NODES);
        let mut layout = Self {
            dropped_nodes: total_nodes.saturating_sub(count),
            ..Self::default()
        };
        let inner_keys = match keys.get(..count) {
            Some(inner_keys) => inner_keys,
            None => &[],
        };
        layout.edges = visual_edges(edges, count);
        layout.dropped_edges = edges.len().saturating_sub(layout.edges.len());
        (layout.offsets, layout.neighbours) = adjacency(&layout.edges, count);
        layout.radii = (0..count)
            .map(|node| {
                let degree = count_f64(layout.degree(node));
                to_f32(f64::from(DOT_RADIUS) + (degree.sqrt() - 1.0).clamp(0.0, HUB_GROWTH))
            })
            .collect();
        let items = layout.items(inner_keys, service_of);
        layout.place(&items);
        layout
    }

    fn items(&mut self, keys: &[&str], service_of: &[usize]) -> Vec<Item> {
        let count = keys.len();
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| {
            self.degree(b)
                .cmp(&self.degree(a))
                .then_with(|| keys.get(a).cmp(&keys.get(b)))
        });
        let mut visited = vec![false; count];
        let mut slot = vec![None; count];
        let mut connected = Vec::new();
        let mut alone: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &start in &order {
            if !visit(&mut visited, start) {
                continue;
            }
            if self.degree(start) == 0 {
                let service = service_of.get(start).map_or(usize::MAX, |service| *service);
                alone.entry(service).or_default().push(start);
                continue;
            }
            let (members, depth) = self.component(start, &mut visited);
            if members.len() < 2 {
                let service = service_of.get(start).map_or(usize::MAX, |service| *service);
                alone.entry(service).or_default().push(start);
                continue;
            }
            connected.push(self.relax_component(members, &depth, keys, &mut slot));
        }
        self.connected_groups = connected.len();
        self.standalone = alone.values().map(Vec::len).sum();
        connected.sort_by(|a, b| {
            b.members
                .len()
                .cmp(&a.members.len())
                .then_with(|| first_key(a, keys).cmp(&first_key(b, keys)))
        });
        let mut groups: Vec<Item> = alone
            .into_iter()
            .map(|(service, mut members)| {
                members.sort_by(|&a, &b| keys.get(a).cmp(&keys.get(b)));
                self.sunflower(members, service)
            })
            .collect();
        groups.sort_by_key(|group| std::cmp::Reverse(group.members.len()));
        connected.extend(groups);
        connected
    }

    fn component(&self, start: usize, visited: &mut [bool]) -> (Vec<usize>, Vec<usize>) {
        let mut members = vec![start];
        let mut depth = vec![0_usize];
        let mut head = 0;
        while let Some(&node) = members.get(head) {
            let level = depth.get(head).map_or(0, |level| *level).saturating_add(1);
            for &next in self
                .neighbours_of(node)
                .iter()
                .filter(|&&next| visit(visited, next))
            {
                members.push(next);
                depth.push(level);
            }
            head = head.saturating_add(1);
        }
        (members, depth)
    }

    fn relax_component(
        &self,
        members: Vec<usize>,
        depth: &[usize],
        keys: &[&str],
        slot: &mut [Option<usize>],
    ) -> Item {
        let mut ordered: Vec<(usize, usize)> = depth.iter().copied().zip(members).collect();
        ordered.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| keys.get(a.1).cmp(&keys.get(b.1)))
        });
        let (depth_iter, members_iter): (Vec<usize>, Vec<usize>) = ordered.into_iter().unzip();
        for (local, &node) in members_iter.iter().enumerate() {
            if let Some(entry) = slot.get_mut(node) {
                *entry = Some(local);
            }
        }
        let mut links = Vec::new();
        for (local, &node) in members_iter.iter().enumerate() {
            let neighbours = self
                .neighbours_of(node)
                .iter()
                .filter_map(|&next| slot.get(next).copied().flatten())
                .filter(|&other| local < other);
            links.extend(neighbours.map(|other| (local, other)));
        }
        links.sort_unstable();
        let radii: Vec<f64> = members_iter
            .iter()
            .map(|&node| self.radius64(node))
            .collect();
        if let Some((&center, leaves)) = members_iter.split_first()
            && leaves.len() >= 7
            && self.degree(center) == leaves.len()
            && links.len() == leaves.len()
        {
            return radial_star(members_iter, &radii);
        }
        let mut local = seed(&members_iter, &depth_iter, keys);
        let relaxed = force_directed(&mut local, &links);
        let separated = separate(&mut local, &radii);
        let radius = recentre(&mut local, &radii);
        Item {
            members: members_iter,
            local,
            radius,
            service: None,
            checks: relaxed.saturating_add(separated),
        }
    }

    fn sunflower(&self, members: Vec<usize>, service: usize) -> Item {
        let spacing = f64::from(DOT_RADIUS * 2.0 + DOT_GAP);
        let mut local: Vec<[f64; 2]> = (0..members.len())
            .map(|index| {
                let step = count_f64(index);
                let distance = spacing * 0.62 * (step + 0.5).sqrt();
                let angle = step * GOLDEN_ANGLE;
                [distance * angle.cos(), distance * angle.sin()]
            })
            .collect();
        let radii: Vec<f64> = members.iter().map(|&node| self.radius64(node)).collect();
        let checks = separate(&mut local, &radii);
        let radius = recentre(&mut local, &radii);
        Item {
            members,
            local,
            radius,
            service: Some(service),
            checks,
        }
    }

    fn place(&mut self, items: &[Item]) {
        self.pair_checks = items
            .iter()
            .fold(0_usize, |sum, item| sum.saturating_add(item.checks));
        let centres = if self.radii.len() > 5_000 {
            pack_large(items.iter().map(|item| item.radius).collect())
        } else {
            pack(items.iter().map(|item| item.radius))
        };
        let count = self.radii.len();
        let mut points = vec![[0.0_f64; 2]; count];
        let (mut min_x, mut min_y) = (f64::MAX, f64::MAX);
        let (mut max_x, mut max_y) = (f64::MIN, f64::MIN);
        for (item, centre) in items.iter().zip(&centres) {
            for (&node, local) in item.members.iter().zip(&item.local) {
                let point = [centre[0] + local[0], centre[1] + local[1]];
                let radius = self.radius64(node);
                min_x = min_x.min(point[0] - radius);
                min_y = min_y.min(point[1] - radius);
                max_x = max_x.max(point[0] + radius);
                max_y = max_y.max(point[1] + radius);
                store_point(&mut points, node, point);
            }
            if item.service.is_some() {
                max_y = max_y.max(centre[1] + item.radius + f64::from(CAPTION_ROOM));
            }
        }
        if count == 0 {
            return;
        }
        let pad = f64::from(PADDING);
        let shift = [pad - min_x, pad - min_y];
        self.points = points
            .iter()
            .map(|point| [to_f32(point[0] + shift[0]), to_f32(point[1] + shift[1])])
            .collect();
        self.hit_grid = HitGrid::build(&self.points, &self.radii);
        self.edge_bounds = self
            .edges
            .chunks(EDGES_PER_BLOCK)
            .map(|edges| {
                let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for [x, y] in edges
                    .iter()
                    .flat_map(|edge| [edge.from, edge.to])
                    .filter_map(|node| self.point(node))
                {
                    bounds[0] = bounds[0].min(x);
                    bounds[1] = bounds[1].min(y);
                    bounds[2] = bounds[2].max(x);
                    bounds[3] = bounds[3].max(y);
                }
                bounds
            })
            .collect();
        self.groups = items
            .iter()
            .zip(&centres)
            .map(|(item, centre)| Group {
                centre: [to_f32(centre[0] + shift[0]), to_f32(centre[1] + shift[1])],
                radius: to_f32(item.radius),
                size: item.members.len(),
                service: item.service,
            })
            .collect();
        self.width = to_f32(max_x - min_x + pad * 2.0);
        self.height = to_f32(max_y - min_y + pad * 2.0);
    }

    fn radius64(&self, node: usize) -> f64 {
        f64::from(self.radii.get(node).map_or(DOT_RADIUS, |radius| *radius))
    }

    #[must_use]
    pub fn degree(&self, node: usize) -> usize {
        self.neighbours_of(node).len()
    }

    #[must_use]
    pub fn neighbours_of(&self, node: usize) -> &[usize] {
        let start = self.offsets.get(node).map_or(0, |offset| *offset);
        let end = self
            .offsets
            .get(node.saturating_add(1))
            .map_or(start, |offset| *offset);
        match self.neighbours.get(start..end) {
            Some(neighbours) => neighbours,
            None => &[],
        }
    }

    #[must_use]
    pub fn point(&self, node: usize) -> Option<[f32; 2]> {
        self.points.get(node).copied()
    }

    #[must_use]
    pub fn radius(&self, node: usize) -> f32 {
        self.radii.get(node).map_or(DOT_RADIUS, |radius| *radius)
    }

    #[must_use]
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    pub(super) fn edge_candidates(
        &self,
        [left, top, right, bottom]: [f32; 4],
    ) -> impl Iterator<Item = &[EstateEdge]> {
        self.edges
            .chunks(EDGES_PER_BLOCK)
            .zip(&self.edge_bounds)
            .filter(move |(_, bounds)| {
                bounds[2] >= left && bounds[0] <= right && bounds[3] >= top && bounds[1] <= bottom
            })
            .map(|(edges, _)| edges)
    }

    #[must_use]
    pub fn edges(&self) -> &[EstateEdge] {
        &self.edges
    }

    #[must_use]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    #[must_use]
    pub fn largest_service_group(&self) -> Option<&Group> {
        self.groups
            .iter()
            .filter(|group| group.service.is_some())
            .max_by_key(|group| (group.size, std::cmp::Reverse(group.service)))
    }

    #[must_use]
    pub fn service_group(&self, rank: usize) -> Option<&Group> {
        self.groups.iter().find(|group| group.service == Some(rank))
    }

    #[must_use]
    pub const fn node_count(&self) -> usize {
        self.points.len()
    }

    #[must_use]
    pub const fn connected_groups(&self) -> usize {
        self.connected_groups
    }

    #[must_use]
    pub const fn standalone(&self) -> usize {
        self.standalone
    }

    #[must_use]
    pub const fn dropped_nodes(&self) -> usize {
        self.dropped_nodes
    }

    #[must_use]
    pub const fn dropped_edges(&self) -> usize {
        self.dropped_edges
    }

    #[must_use]
    pub const fn pair_checks(&self) -> usize {
        self.pair_checks
    }

    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> f32 {
        self.height
    }

    #[must_use]
    pub fn hit_test(&self, x: f32, y: f32, slop: f32) -> Option<usize> {
        self.pick(x, y, slop, 0.0)
    }

    pub(super) fn pick(&self, x: f32, y: f32, slop: f32, minimum: f32) -> Option<usize> {
        if !self.hit_grid.valid {
            return self.hit_test_linear(x, y, slop, minimum);
        }
        let reach = self.hit_grid.max_radius.max(minimum) + slop;
        if reach < 0.0 {
            return None;
        }
        if !reach.is_finite() {
            return self.hit_test_linear(x, y, slop, minimum);
        }
        let scale = f64::from(x.abs().max(y.abs()).max(reach.abs()).max(1.0));
        let margin = f64::from(f32::EPSILON) * scale * 4.0;
        let Some((min_x, max_x, min_y, max_y)) = hit_cell_bounds(x, y, f64::from(reach) + margin)
        else {
            return self.hit_test_linear(x, y, slop, minimum);
        };
        let mut best: Option<(usize, f32)> = None;
        let nodes = (min_x..=max_x)
            .flat_map(|cell_x| (min_y..=max_y).map(move |cell_y| (cell_x, cell_y)))
            .filter_map(|cell| self.hit_grid.cells.get(&cell))
            .flatten();
        for &node in nodes {
            let Some((point, radius)) = self.points.get(node).zip(self.radii.get(node)) else {
                continue;
            };
            let distance = (point[0] - x).hypot(point[1] - y);
            let nearer = best.is_none_or(|(nearest_node, nearest)| {
                distance < nearest || (distance == nearest && node < nearest_node)
            });
            if distance <= radius.max(minimum) + slop && nearer {
                best = Some((node, distance));
            }
        }
        best.map(|(node, _)| node)
    }

    fn hit_test_linear(&self, x: f32, y: f32, slop: f32, minimum: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (node, (point, radius)) in self.points.iter().zip(&self.radii).enumerate() {
            let distance = (point[0] - x).hypot(point[1] - y);
            if distance <= radius.max(minimum) + slop
                && best.is_none_or(|(_, nearest)| distance < nearest)
            {
                best = Some((node, distance));
            }
        }
        best.map(|(node, _)| node)
    }
}

fn visit(visited: &mut [bool], node: usize) -> bool {
    visited
        .get_mut(node)
        .is_some_and(|flag| !std::mem::replace(flag, true))
}

fn store_point(points: &mut [[f64; 2]], node: usize, point: [f64; 2]) {
    if let Some(slot) = points.get_mut(node) {
        *slot = point;
    }
}

fn first_key<'a>(item: &Item, keys: &[&'a str]) -> Option<&'a str> {
    item.members
        .first()
        .and_then(|&node| keys.get(node).copied())
}

fn visual_edges(edges: &[(usize, usize)], count: usize) -> Vec<EstateEdge> {
    let mut kept: Vec<EstateEdge> = edges
        .iter()
        .filter(|(from, to)| from != to && *from < count && *to < count)
        .map(|&(from, to)| EstateEdge {
            from: from.min(to),
            to: from.max(to),
        })
        .collect();
    kept.sort_unstable_by_key(|edge| (edge.from, edge.to));
    kept.dedup();
    kept
}

fn adjacency(edges: &[EstateEdge], count: usize) -> (Vec<usize>, Vec<usize>) {
    let mut pairs: Vec<(usize, usize)> = edges
        .iter()
        .flat_map(|edge| [(edge.from, edge.to), (edge.to, edge.from)])
        .collect();
    pairs.sort_unstable();
    let mut offsets = vec![0_usize; count.saturating_add(1)];
    for &(from, _) in &pairs {
        if let Some(slot) = offsets.get_mut(from.saturating_add(1)) {
            *slot = slot.saturating_add(1);
        }
    }
    let mut running = 0_usize;
    for slot in &mut offsets {
        running = running.saturating_add(*slot);
        *slot = running;
    }
    (offsets, pairs.into_iter().map(|(_, to)| to).collect())
}

fn seed(members: &[usize], depth: &[usize], keys: &[&str]) -> Vec<[f64; 2]> {
    let deepest = depth.iter().copied().max().unwrap_or(0);
    let mut ring_size = vec![0_usize; deepest.saturating_add(1)];
    for &level in depth {
        if let Some(size) = ring_size.get_mut(level) {
            *size = size.saturating_add(1);
        }
    }
    let mut ring_seen = vec![0_usize; ring_size.len()];
    members
        .iter()
        .zip(depth)
        .map(|(&node, &level)| {
            let seen = ring_seen.get_mut(level).map_or(0, |seen| {
                let index = *seen;
                *seen = seen.saturating_add(1);
                index
            });
            let size = count_f64(ring_size.get(level).map_or(1, |size| *size).max(1));
            let jitter = keys.get(node).map_or(0.0, |key| unit(key));
            let angle = TAU * (count_f64(seen) + jitter * 0.35) / size + count_f64(level) * 0.9;
            let distance = LINK * count_f64(level);
            [distance * angle.cos(), distance * angle.sin()]
        })
        .collect()
}

fn radial_star(members: Vec<usize>, radii: &[f64]) -> Item {
    let leaf = radii
        .iter()
        .skip(1)
        .copied()
        .fold(f64::from(DOT_RADIUS), f64::max);
    let pitch = leaf * 2.0 + f64::from(DOT_GAP);
    let hub = radii.first().map_or(f64::from(DOT_RADIUS), |hub| *hub);
    let mut radius = hub + leaf + f64::from(DOT_GAP);
    let mut local = Vec::with_capacity(members.len());
    local.push([0.0, 0.0]);
    let mut phase = 0.0;
    for _ in 0..members.len() {
        if local.len() >= members.len() {
            break;
        }
        let capacity = std::f64::consts::PI / (pitch / (2.0 * radius)).asin();
        let remaining = members.len().saturating_sub(local.len());
        let count = (1..=remaining)
            .take_while(|&n| count_f64(n) <= capacity)
            .count()
            .max(1);
        for n in 0..count {
            let angle = phase + TAU * count_f64(n) / count_f64(count);
            local.push([radius * angle.cos(), radius * angle.sin()]);
        }
        radius += pitch;
        phase += GOLDEN_ANGLE;
    }
    Item {
        members,
        local,
        radius: radius - pitch + leaf,
        service: None,
        checks: 0,
    }
}

pub(super) fn whole(value: f64) -> usize {
    if value.is_nan() || value < 1.0 {
        return 0;
    }
    if value >= 4_294_967_296.0 {
        return match usize::try_from(u32::MAX) {
            Ok(value) => value,
            Err(_) => usize::MAX,
        };
    }
    let bits = value.to_bits();
    let exponent = (bits >> 52) & 0x7ff;
    let mantissa = (bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
    let shift = 1075_u64.saturating_sub(exponent);
    let shift = u32::try_from(shift).unwrap_or(63);
    let mantissa = mantissa.checked_shr(shift).unwrap_or(0);
    usize::try_from(mantissa).unwrap_or(usize::MAX)
}

fn recentre(points: &mut [[f64; 2]], radii: &[f64]) -> f64 {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for point in points.iter() {
        min_x = min_x.min(point[0]);
        min_y = min_y.min(point[1]);
        max_x = max_x.max(point[0]);
        max_y = max_y.max(point[1]);
    }
    if points.is_empty() {
        return 0.0;
    }
    let centre = [(min_x + max_x) * 0.5, (min_y + max_y) * 0.5];
    let mut radius = 0.0_f64;
    for (point, node_radius) in points.iter_mut().zip(radii) {
        point[0] -= centre[0];
        point[1] -= centre[1];
        radius = radius.max(point[0].hypot(point[1]) + node_radius);
    }
    radius
}

fn pack_large(radii: Vec<f64>) -> Vec<[f64; 2]> {
    let mut order: Vec<_> = radii.iter().copied().enumerate().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let area = radii
        .iter()
        .map(|radius| (2.0 * radius + PACK_GAP).powi(2))
        .sum::<f64>();
    let width = (area * ASPECT)
        .sqrt()
        .max(order.first().map_or(0.0, |(_, r)| 2.0 * r + PACK_GAP));
    let mut centres = vec![[0.0; 2]; radii.len()];
    let mut shelves: Vec<(f64, f64, f64)> = Vec::new();
    let mut height = 0.0;
    for (index, radius) in order {
        let size = radius * 2.0 + PACK_GAP;
        let shelf = shelves
            .iter_mut()
            .filter(|(_, _, x)| *x + size <= width)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let centre = if let Some((top, h, x)) = shelf {
            let point = [*x + size / 2.0, *top + *h / 2.0];
            *x += size;
            point
        } else {
            shelves.push((height, size, size));
            let point = [size / 2.0, height + size / 2.0];
            height += size;
            point
        };
        if let Some(place) = centres.get_mut(index) {
            *place = centre;
        }
    }
    centres
}

fn pack(radii: impl ExactSizeIterator<Item = f64>) -> Vec<[f64; 2]> {
    if radii.len() <= PACK_GRID_THRESHOLD {
        return pack_linear(radii);
    }
    let collected_radii: Vec<f64> = radii.collect();
    match pack_spatial(&collected_radii) {
        Some(packed) => packed,
        None => pack_linear(collected_radii.iter().copied()),
    }
}

fn pack_linear(radii: impl Iterator<Item = f64>) -> Vec<[f64; 2]> {
    let mut placed: Vec<([f64; 2], f64)> = Vec::new();
    for radius in radii {
        let spot = placed.first().map_or(Some([0.0, 0.0]), |&(_, first)| {
            free_spot(&placed, first, radius)
        });
        let centre = match spot {
            Some(centre) => centre,
            None => beyond(&placed, radius),
        };
        placed.push((centre, radius));
    }
    placed.into_iter().map(|(centre, _)| centre).collect()
}

fn pack_spatial(radii: &[f64]) -> Option<Vec<[f64; 2]>> {
    if radii
        .iter()
        .any(|radius| !radius.is_finite() || *radius < 0.0)
    {
        return None;
    }
    let maximum = radii.iter().copied().fold(0.0_f64, f64::max);
    let cell_size = maximum * 2.0 + PACK_GAP;
    if !cell_size.is_finite() || cell_size <= 0.0 {
        return None;
    }
    let mut placed = Vec::with_capacity(radii.len());
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for &radius in radii {
        let centre = placed.first().map_or(Some([0.0, 0.0]), |&(_, first)| {
            free_spot_spatial(&placed, &cells, cell_size, first, radius)
        });
        let inner_centre = match centre {
            Some(centre) => centre,
            None => beyond(&placed, radius),
        };
        let cell = pack_cell(inner_centre, cell_size)?;
        cells.entry(cell).or_default().push(placed.len());
        placed.push((inner_centre, radius));
    }
    Some(placed.into_iter().map(|(centre, _)| centre).collect())
}

fn pack_cell(point: [f64; 2], cell_size: f64) -> Option<(i32, i32)> {
    Some((
        grid_axis_cell(point[0], cell_size)?,
        grid_axis_cell(point[1], cell_size)?,
    ))
}

fn free_spot_spatial(
    placed: &[([f64; 2], f64)],
    cells: &HashMap<(i32, i32), Vec<usize>>,
    cell_size: f64,
    first: f64,
    radius: f64,
) -> Option<[f64; 2]> {
    find_ring_spot(first, radius, |candidate| {
        spatial_clear(placed, cells, cell_size, candidate, radius)
    })
}

fn find_ring_spot(
    first: f64,
    radius: f64,
    mut is_clear: impl FnMut([f64; 2]) -> bool,
) -> Option<[f64; 2]> {
    let step = (radius * 0.5).max(LINK * 0.4);
    let start = first + radius + PACK_GAP;
    for ring in 0..MAX_RINGS {
        let distance = start + f64::from(ring) * step;
        let angle_step = (step / distance).min(TAU / 8.0);
        let phase = f64::from(ring) * 0.61;
        if let Some(candidate) = scan_ring(distance, angle_step, phase, &mut is_clear) {
            return Some(candidate);
        }
    }
    None
}

fn scan_ring(
    distance: f64,
    angle_step: f64,
    phase: f64,
    is_clear: &mut impl FnMut([f64; 2]) -> bool,
) -> Option<[f64; 2]> {
    for sample in 0..MAX_SAMPLES {
        let turn = f64::from(sample) * angle_step;
        if turn >= TAU {
            break;
        }
        let angle = phase + turn;
        let candidate = [distance * angle.cos() * ASPECT, distance * angle.sin()];
        if is_clear(candidate) {
            return Some(candidate);
        }
    }
    None
}

fn spatial_clear(
    placed: &[([f64; 2], f64)],
    cells: &HashMap<(i32, i32), Vec<usize>>,
    cell_size: f64,
    candidate: [f64; 2],
    radius: f64,
) -> bool {
    let Some((cell_x, cell_y)) = pack_cell(candidate, cell_size) else {
        return placed.iter().all(|(centre, other)| {
            (candidate[0] - centre[0]).hypot(candidate[1] - centre[1]) >= radius + other + PACK_GAP
        });
    };
    let neighbours = |cell: i32| (-2..=2).filter_map(move |offset| cell.checked_add(offset));
    let mut nearby = neighbours(cell_x)
        .flat_map(|x| neighbours(cell_y).map(move |y| (x, y)))
        .filter_map(|cell| cells.get(&cell))
        .flatten()
        .filter_map(|&index| placed.get(index));
    !nearby.any(|(centre, other)| {
        (candidate[0] - centre[0]).hypot(candidate[1] - centre[1]) < radius + other + PACK_GAP
    })
}

fn free_spot(placed: &[([f64; 2], f64)], first: f64, radius: f64) -> Option<[f64; 2]> {
    find_ring_spot(first, radius, |candidate| {
        placed.iter().all(|(centre, other)| {
            (candidate[0] - centre[0]).hypot(candidate[1] - centre[1]) >= radius + other + PACK_GAP
        })
    })
}

fn beyond(placed: &[([f64; 2], f64)], radius: f64) -> [f64; 2] {
    let right = placed
        .iter()
        .map(|(centre, other)| centre[0] + other)
        .fold(0.0_f64, f64::max);
    [right + radius + PACK_GAP, 0.0]
}

#[cfg(test)]
mod hit_grid_tests {
    use super::*;

    fn layout(points: Vec<[f32; 2]>, radii: Vec<f32>) -> EstateLayout {
        let hit_grid = HitGrid::build(&points, &radii);
        EstateLayout {
            points,
            radii,
            hit_grid,
            ..EstateLayout::default()
        }
    }

    #[test]
    fn grid_hit_tests_match_the_linear_reference_across_cells_and_slop() {
        let points: Vec<_> = (0..500)
            .map(|node| {
                [
                    to_f32(count_f64(node % 37) * 31.75 - 200.0),
                    to_f32(count_f64(node / 37) * 29.25 - 100.0),
                ]
            })
            .collect();
        let radii: Vec<_> = (0..points.len())
            .map(|node| to_f32(f64::from(DOT_RADIUS) + count_f64(node % 6)))
            .collect();
        let layout = layout(points, radii);
        for slop in [-5.0, 0.0, 4.0, 20.0, 400.0] {
            for raw_x in (-256..=960).step_by(13) {
                let x = to_f32(f64::from(raw_x) * 0.75);
                for y in (-160..=400).step_by(37) {
                    let converted_y = to_f32(f64::from(y) * 0.75);
                    assert_eq!(
                        layout.hit_test(x, converted_y, slop),
                        layout.hit_test_linear(x, converted_y, slop, 0.0),
                        "at ({x}, {converted_y}) with slop {slop}"
                    );
                }
            }
        }
    }

    #[test]
    fn equal_distance_hits_keep_the_lower_node_index_across_cells() {
        let layout = layout(vec![[33.0, 0.0], [31.0, 0.0]], vec![6.0, 6.0]);
        assert_eq!(layout.hit_test(32.0, 0.0, 0.0), Some(0));
        assert_eq!(
            layout.hit_test(32.0, 0.0, 0.0),
            layout.hit_test_linear(32.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn spatial_packing_matches_the_linear_reference_for_varied_group_sizes() {
        let varied: Vec<_> = (0..96).map(|index| 6.0 + count_f64(index % 6)).collect();
        let mut hubs = vec![400.0, 350.0, 120.0];
        hubs.extend((0..48).map(|index| 6.0 + count_f64(index % 6)));
        for radii in [vec![10.0; 96], varied, hubs] {
            assert_eq!(
                pack_spatial(&radii),
                Some(pack_linear(radii.iter().copied()))
            );
        }
    }
}

#[test]
fn star_layout_preserves_all_spokes_and_clearance() {
    let n = 592;
    let names: Vec<_> = (0..n).map(|i| i.to_string()).collect();
    let keys: Vec<_> = names.iter().map(String::as_str).collect();
    let edges: Vec<_> = (1..n).map(|i| (0, i)).collect();
    let m = EstateLayout::compute(&keys, &vec![0; n], &edges);
    assert_eq!(m.degree(0), n - 1);
    for i in 0..n {
        let [x, y] = m.point(i).unwrap();
        for j in 0..i {
            let [a, b] = m.point(j).unwrap();
            assert!((x - a).hypot(y - b) + 0.01 >= m.radius(i) + m.radius(j) + DOT_GAP);
        }
    }
}
