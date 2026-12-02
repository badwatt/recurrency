//! Recurrency API Library
//!
//! This module exposes internal components for testing.
#![forbid(unsafe_code)]

pub mod accounts;
pub mod admin;
pub mod ai;
pub mod auth;
pub mod backup;
pub mod cli;
#[cfg(feature = "embedded-web")]
pub mod embedded_web;

pub mod categories;
pub mod currency;
pub mod debts;
pub mod demo;
pub mod email;
pub mod logos;
pub mod notifications;
pub mod one_off_payments;
pub mod preferences;
pub mod reports;
pub mod shared;
pub mod subscriptions;
