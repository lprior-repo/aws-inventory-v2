fn main() {
    let a: Vec<String> = std::env::args().collect();
    print!(
        "{}",
        fixtures::xml_body(&a[1], a[2].parse().unwrap(), a[3].parse().unwrap()).unwrap()
    );
}
