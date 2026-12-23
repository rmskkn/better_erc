//! `LEAK` - quiescent current: what draws from a rail in every power state, on the rails of
//! [`erc_analysis::power`] and the values of [`erc_analysis::value`]

pub(crate) mod battery;
mod leak_1;
mod leak_2;
mod leak_3;
pub(crate) mod leak_4;
mod leak_5;
mod leak_6;
mod leak_7;
