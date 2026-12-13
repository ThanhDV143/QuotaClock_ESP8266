use quotaclock::lan::discover;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::args()
        .nth(1)
        .ok_or("Pass the clock's private IPv4 address.")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let found = runtime
        .block_on(discover(address.trim()))
        .map_err(|error| error.message())?;
    println!("{}", serde_json::to_string_pretty(&found)?);
    Ok(())
}
