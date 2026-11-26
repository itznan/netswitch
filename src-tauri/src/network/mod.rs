// NetSwitch | Author: itznan | 2026

pub mod dhcp_dns;
pub mod list;
pub mod model;
pub mod priority;
pub mod speedtest;
pub mod toggle;

use crate::error::AppError;
use std::sync::Mutex;

static ACTION_LOCK: Mutex<()> = Mutex::new(());

pub fn mutate_and_list<F>(work: F) -> Result<Vec<model::Adapter>, AppError>
where
    F: FnOnce() -> Result<(), AppError>,
{
    let _guard = ACTION_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    work()?;
    list::list_adapters_sync()
}
