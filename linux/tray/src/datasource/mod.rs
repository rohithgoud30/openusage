mod cli_source;
mod fixture_source;

use std::sync::Arc;
use std::thread;

use anyhow::Result;

use crate::model::LimitsEnvelope;

pub use cli_source::CliLimitsSource;
pub use fixture_source::FixtureLimitsSource;

pub trait LimitsSource: Send + Sync {
    fn fetch(&self, force: bool) -> Result<LimitsEnvelope>;
}

pub fn fetch_off_thread<F>(source: Arc<dyn LimitsSource>, force: bool, completion: F)
where
    F: FnOnce(Result<LimitsEnvelope>) + Send + 'static,
{
    thread::spawn(move || {
        let result = source.fetch(force);
        glib::MainContext::default().invoke(move || completion(result));
    });
}
