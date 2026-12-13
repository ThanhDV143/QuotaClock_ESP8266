use quotaclock::claude::{self, INPUT_LIMIT};
use std::{
    io::{self, Read},
    time::{SystemTime, UNIX_EPOCH},
};

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin().take(INPUT_LIMIT + 1).read_to_end(&mut bytes)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs() as i64;
    if let Some(path) = claude::cache_path() {
        let available = claude::capture(&bytes, now, &path)
            .map_err(|_| io::Error::other("could not record quota fields"))?;
        println!(
            "{}",
            if available {
                "QuotaClock · usage copied locally"
            } else {
                "QuotaClock · usage unavailable"
            }
        );
    }
    Ok(())
}
