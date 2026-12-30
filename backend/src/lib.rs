pub mod analysis;
pub mod api;
pub mod db;
pub mod dto;
pub mod ingestion;
pub mod migrations;
pub mod ops;
pub mod personal_rss;
pub mod rights;
pub mod seed;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
pub(crate) mod test_db;
