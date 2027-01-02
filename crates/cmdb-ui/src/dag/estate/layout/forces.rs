use super::{DOT_GAP, LINK, count_f64, whole};

const PAIR_BUDGET: usize = 6_000_000;
const MIN_ITERATIONS: usize = 24;
const MAX_ITERATIONS: usize = 240;
const SEPARATION_PASSES: usize = 48;
const REPEL_REACH: f64 = LINK * 2.0;
const GRID_CELLS_PER_POINT: usize = 4;
const GRAVITY: f64 = 0.012;

pub(super) fn force_directed(points: &mut [[f64; 2]], links: &[(usize, usize)]) -> usize {
    let count = points.len();
    let pairs = count.saturating_mul(count).max(1);
    let iterations = PAIR_BUDGET
        .checked_div(pairs)
        .unwrap_or(MIN_ITERATIONS)
        .clamp(MIN_ITERATIONS, MAX_ITERATIONS);
    let start = LINK * count_f64(count).sqrt().max(2.0) * 0.6;
    let mut displacement = vec![[0.0_f64; 2]; count];
    let mut grid = Grid::default();
    let mut checks = 0_usize;
    for iteration in 0..iterations {
        let progress = count_f64(iteration) / count_f64(iterations);
        let temperature = start * (1.0 - progress) + LINK * 0.02;
        grid.rebuild(points, REPEL_REACH);
        checks = checks.saturating_add(repel(points, &mut displacement, &grid));
        attract(points, &mut displacement, links);
        advance_points(points, &displacement, temperature);
    }
    checks
}

fn advance_points(points: &mut [[f64; 2]], displacement: &[[f64; 2]], temperature: f64) {
    for (point, push) in points.iter_mut().zip(displacement) {
        let inner_push = [push[0] - point[0] * GRAVITY, push[1] - point[1] * GRAVITY];
        let length = inner_push[0].hypot(inner_push[1]);
        if length > f64::EPSILON {
            let step = length.min(temperature) / length;
            point[0] += inner_push[0] * step;
            point[1] += inner_push[1] * step;
        }
    }
}

fn coincident_push(index: usize, other: usize) -> f64 {
    if index < other { -LINK } else { LINK }
}

fn repel(points: &[[f64; 2]], displacement: &mut [[f64; 2]], grid: &Grid) -> usize {
    let k2 = LINK * LINK;
    let reach2 = REPEL_REACH * REPEL_REACH;
    let mut checks = 0_usize;
    for (index, (point, push)) in points.iter().zip(displacement.iter_mut()).enumerate() {
        let mut total = [0.0_f64, 0.0];
        grid.near(*point, |other_index| {
            if other_index == index {
                return;
            }
            let Some(other) = points.get(other_index) else {
                return;
            };
            checks = checks.saturating_add(1);
            let (dx, dy) = (point[0] - other[0], point[1] - other[1]);
            let distance2 = dx * dx + dy * dy;
            if distance2 >= reach2 {
                return;
            }
            if distance2 < 1e-6 {
                total[0] += coincident_push(index, other_index);
                return;
            }
            total[0] += dx * k2 / distance2;
            total[1] += dy * k2 / distance2;
        });
        *push = total;
    }
    checks
}

fn attract(points: &[[f64; 2]], displacement: &mut [[f64; 2]], links: &[(usize, usize)]) {
    for &(a, b) in links {
        let (Some(pa), Some(pb)) = (points.get(a), points.get(b)) else {
            continue;
        };
        let (dx, dy) = (pa[0] - pb[0], pa[1] - pb[1]);
        let pull = dx.hypot(dy) / LINK;
        if let Some(push) = displacement.get_mut(a) {
            push[0] -= dx * pull;
            push[1] -= dy * pull;
        }
        if let Some(push) = displacement.get_mut(b) {
            push[0] += dx * pull;
            push[1] += dy * pull;
        }
    }
}

pub(super) fn separate(points: &mut [[f64; 2]], radii: &[f64]) -> usize {
    let gap = f64::from(DOT_GAP);
    let widest = radii.iter().copied().fold(0.0_f64, f64::max);
    let reach = widest * 2.0 + gap;
    let mut displacement = vec![[0.0_f64; 2]; points.len()];
    let mut grid = Grid::default();
    let mut checks = 0_usize;
    for _ in 0..SEPARATION_PASSES {
        grid.rebuild(points, reach);
        let overlapping = separation_pass(points, radii, &grid, &mut displacement, &mut checks);
        if !overlapping {
            break;
        }
        for (point, push) in points.iter_mut().zip(&displacement) {
            point[0] += push[0];
            point[1] += push[1];
        }
    }
    checks
}

fn separation_pass(
    points: &[[f64; 2]],
    radii: &[f64],
    grid: &Grid,
    displacement: &mut [[f64; 2]],
    checks: &mut usize,
) -> bool {
    let mut overlapping = false;
    let gap = f64::from(DOT_GAP);
    for (index, push) in displacement.iter_mut().enumerate() {
        let (Some(point), Some(radius)) = (points.get(index), radii.get(index)) else {
            continue;
        };
        let (mut total_x, mut total_y) = (0.0_f64, 0.0_f64);
        grid.near(*point, |other_index| {
            let (Some(other), Some(other_radius)) =
                (points.get(other_index), radii.get(other_index))
            else {
                return;
            };
            if other_index == index {
                return;
            }
            *checks = checks.saturating_add(1);
            let need = radius + other_radius + gap;
            let &[x, y] = point;
            let &[other_x, other_y] = other;
            let (dx, dy) = (x - other_x, y - other_y);
            let distance = dx.hypot(dy);
            if distance >= need {
                return;
            }
            overlapping = true;
            let (ux, uy) = overlap_direction(index, other_index, dx, dy, distance);
            let amount = (need - distance) * 0.52;
            total_x += ux * amount;
            total_y += uy * amount;
        });
        *push = [total_x, total_y];
    }
    overlapping
}

fn overlap_direction(
    index: usize,
    other_index: usize,
    dx: f64,
    dy: f64,
    distance: f64,
) -> (f64, f64) {
    if distance > 1e-9 {
        (dx / distance, dy / distance)
    } else if index < other_index {
        (-1.0, 0.0)
    } else {
        (1.0, 0.0)
    }
}

#[derive(Default)]
struct Grid {
    cell: f64,
    origin: [f64; 2],
    columns: usize,
    rows: usize,
    starts: Vec<usize>,
    members: Vec<usize>,
    cells: Vec<usize>,
}

impl Grid {
    fn rebuild(&mut self, points: &[[f64; 2]], reach: f64) {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for point in points {
            min_x = min_x.min(point[0]);
            min_y = min_y.min(point[1]);
            max_x = max_x.max(point[0]);
            max_y = max_y.max(point[1]);
        }
        if points.is_empty() {
            (min_x, min_y, max_x, max_y) = (0.0, 0.0, 0.0, 0.0);
        }
        let (span_x, span_y) = ((max_x - min_x).max(0.0), (max_y - min_y).max(0.0));
        let budget = count_f64(points.len().saturating_mul(GRID_CELLS_PER_POINT).max(1));
        let sparse = ((span_x + reach) * (span_y + reach) / budget).sqrt();
        self.cell = reach.max(sparse).max(1e-6);
        self.origin = [min_x, min_y];
        self.columns = whole(span_x / self.cell).saturating_add(1);
        self.rows = whole(span_y / self.cell).saturating_add(1);
        let total = self.columns.saturating_mul(self.rows);
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        cells.extend(points.iter().map(|point| self.cell_index(*point)));
        self.cells = cells;
        self.starts.clear();
        self.starts.resize(total.saturating_add(1), 0);
        for &cell in &self.cells {
            if let Some(start) = self.starts.get_mut(cell.saturating_add(1)) {
                *start = start.saturating_add(1);
            }
        }
        let mut running = 0_usize;
        for start in &mut self.starts {
            running = running.saturating_add(*start);
            *start = running;
        }
        self.members.clear();
        self.members.resize(points.len(), 0);
        let mut fill = self.starts.clone();
        for (point, &cell) in self.cells.iter().enumerate() {
            if let Some(next) = fill.get_mut(cell)
                && let Some(slot) = self.members.get_mut(*next)
            {
                *slot = point;
                *next = next.saturating_add(1);
            }
        }
    }

    fn column_row(&self, point: [f64; 2]) -> (usize, usize) {
        let column = whole((point[0] - self.origin[0]) / self.cell);
        let row = whole((point[1] - self.origin[1]) / self.cell);
        (
            column.min(self.columns.saturating_sub(1)),
            row.min(self.rows.saturating_sub(1)),
        )
    }

    fn cell_index(&self, point: [f64; 2]) -> usize {
        let (column, row) = self.column_row(point);
        row.saturating_mul(self.columns).saturating_add(column)
    }

    fn near(&self, point: [f64; 2], mut visit: impl FnMut(usize)) {
        let (column, row) = self.column_row(point);
        let columns =
            column.saturating_sub(1)..=column.saturating_add(1).min(self.columns.saturating_sub(1));
        for y in row.saturating_sub(1)..=row.saturating_add(1).min(self.rows.saturating_sub(1)) {
            let base = y.saturating_mul(self.columns);
            let first = base.saturating_add(*columns.start());
            let last = base.saturating_add(*columns.end()).saturating_add(1);
            let (Some(&from), Some(&to)) = (self.starts.get(first), self.starts.get(last)) else {
                continue;
            };
            for &other in self.members.get(from..to).unwrap_or_default() {
                visit(other);
            }
        }
    }
}
