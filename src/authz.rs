//! Fail-closed authorization policies.

use crate::error::{ForgeError, Result};

/// Authorization decision returned by a [`Policy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Action is permitted.
    Allow,
    /// Action is denied with a safe reason.
    Deny(String),
}

impl Decision {
    /// Converts this decision into `Ok(())` or `Err(ForgeError::Forbidden(_))`.
    pub fn into_result(self) -> Result<()> {
        match self {
            Self::Allow => Ok(()),
            Self::Deny(reason) => Err(ForgeError::Forbidden(reason)),
        }
    }
}

/// Explicit typed authorization policy.
pub trait Policy<Actor, Resource, Action> {
    /// Evaluates whether `actor` may perform `action` on `resource`.
    fn authorize(&self, actor: &Actor, resource: &Resource, action: &Action) -> Decision;
}

/// Evaluates a [`Policy`] and returns `Err(ForgeError::Forbidden)` when denied.
pub fn require<P, Actor, Resource, Action>(
    policy: &P,
    actor: &Actor,
    resource: &Resource,
    action: &Action,
) -> Result<()>
where
    P: Policy<Actor, Resource, Action>,
{
    policy.authorize(actor, resource, action).into_result()
}
