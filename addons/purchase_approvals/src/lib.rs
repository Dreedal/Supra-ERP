// SPDX-License-Identifier: MIT OR Apache-2.0
//! Optional Purchase adapters. Neither installing this bridge nor enabling reviews in
//! one company changes another company's review requirements.

erp_sdk::addon!(
    name = "purchase_approvals",
    depends = ["base", "purchase", "approvals"],
    exact_only = true
);

mod order;
mod request;

pub use request::review_requests;

fn db(e: impl std::fmt::Display) -> erp_sdk::Error {
    erp_sdk::Error::db(format!("Purchase review: {e}"))
}
