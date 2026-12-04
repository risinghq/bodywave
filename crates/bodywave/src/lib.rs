#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod catalogue;
pub mod compare;
pub mod event;
pub mod export;
pub mod fetch;
pub mod fft;
pub mod formats;
pub mod green;
pub mod inversion;
#[cfg(feature = "net")]
pub mod net;
pub mod pipeline;
pub mod plot;
pub mod prep;
pub mod run;
pub mod slip;
pub mod structures;
pub mod sweep;
