use crate::cli::Profile;
use crate::identity::Identity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    FirstRun,
    LockScreen,
    Shell { fingerprint: String },
}
pub struct AppState {
    pub profile: crate::cli::Profile,
    pub screen: Screen,
    identity: Option<crate::identity::Identity>,
}
impl AppState {
    pub fn new(profile: Profile, vault_exists: bool) -> Self {
        let screen = if vault_exists {
            Screen::LockScreen
        } else {
            Screen::FirstRun
        };
        Self {
            profile,
            screen,
            identity: None,
        }
    }
    pub fn unlock_with(&mut self, identity: Identity) {
        self.screen = Screen::Shell {
            fingerprint: identity.short_fingerprint(),
        };
        self.identity = Some(identity);
    }
    pub fn lock(&mut self) {
        self.identity = None;
        self.screen = Screen::LockScreen;
    }
    pub fn is_unlocked(&self) -> bool {
        self.identity.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_transitions_work() {
        // Arrange + Act: test `AppState::new` when no vault exists yet (`vault_exists = false`).
        let mut app = AppState::new(Profile::Alice, false);
        // Assert: should start on FirstRun and be locked.
        assert_eq!(app.screen, Screen::FirstRun);
        assert!(!app.is_unlocked());

        // Act: test `AppState::unlock_with` by giving it a newly generated Identity.
        app.unlock_with(Identity::generate());
        // Assert: `is_unlocked` should now return true.
        assert!(app.is_unlocked());

        // Act: test `AppState::lock` to wipe the identity and lock the screen.
        app.lock();
        // Assert: should be back on LockScreen and `is_unlocked` should be false (`!`).
        assert_eq!(app.screen, Screen::LockScreen);
        assert!(!app.is_unlocked());
    }
}
