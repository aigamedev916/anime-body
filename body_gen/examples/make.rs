//! Builds one person and prints the size and time.
//! Usage: `cargo run --release --example make <body_gen.bin> [height_cm=165 ...]`

use body_gen::{Library, Params, Triangles};
use std::time::Instant;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let file = args.next().ok_or("Give the data file")?;
    let mut params = Params::standard();
    for arg in args {
        let (name, value) = arg.split_once('=').ok_or("Write items like height_cm=165")?;
        params.set(name, value.parse()?)?;
    }
    let data = std::fs::read(file)?;
    let start = Instant::now();
    let library = Library::load(&data)?;
    println!("load {:.0} ms", 1e3 * start.elapsed().as_secs_f64());
    for (name, triangles) in [("light", Triangles::Light), ("standard", Triangles::Standard), ("original", Triangles::Original)] {
        let start = Instant::now();
        let model = library.build(&params, triangles)?;
        let time = 1e3 * start.elapsed().as_secs_f64();
        let top = model.points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        println!("{name}: {} triangles, {} points, height {:.2} cm, {time:.0} ms", model.triangles.len(), model.points.len(), 100.0 * top);
    }
    Ok(())
}
