// SPDX-License-Identifier: MIT OR Apache-2.0
//! Accounting owns posting, currency conversion and reconciliation. Reviewers authorize a
//! snapshot of the draft, never the transient wizard or an arbitrary method invocation.
use erp_sdk::prelude::*;

erp_sdk::addon!(
    name = "account_approvals",
    depends = ["base", "account", "approvals"],
    exact_only = true
);

mod budget;
mod posting;

fn db(error: impl std::fmt::Display) -> Error {
    Error::db(format!("Accounting approval: {error}"))
}
