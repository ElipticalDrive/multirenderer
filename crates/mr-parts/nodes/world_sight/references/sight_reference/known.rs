//! The type's known answers ([`crate::nodes::world_sight::known`]).
use crate::nodes::world_sight::known;
use mr_core::known::Known;

pub fn answers() -> Vec<Known> {
    known::answers(&[])
}
