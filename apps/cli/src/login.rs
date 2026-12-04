//! `bodywave login`.

use bodywave_core::net::login;

use crate::ui::{self, Failure, Spinner};

pub fn login() -> Result<(), Failure> {
    let device = login::start()?;
    // The code goes to standard output even with --quiet: without it the
    // login cannot finish.
    println!("Open {}", device.address);
    println!("and confirm the code {}", device.code);
    {
        let _spinner = Spinner::start("Waiting for the confirmation");
        login::finish(&device)?;
    }
    ui::notice("Logged in to EarthScope.");
    Ok(())
}
