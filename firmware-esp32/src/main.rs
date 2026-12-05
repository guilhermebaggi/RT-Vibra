#[path = "bin/mpu-diagnostic/main.rs"]
mod acquisition;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    acquisition::run(true)
}
