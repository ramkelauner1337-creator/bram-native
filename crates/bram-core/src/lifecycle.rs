use crate::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    Uninitialized,
    Running,
    ShuttingDown,
    Stopped,
}

#[derive(Debug)]
pub struct AppLifecycle {
    state: LifecycleState,
}

impl Default for AppLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl AppLifecycle {
    pub fn new() -> Self {
        Self {
            state: LifecycleState::Uninitialized,
        }
    }

    pub fn state(&self) -> LifecycleState {
        self.state
    }

    pub fn start(&mut self) -> Result<(), CoreError> {
        if self.state != LifecycleState::Uninitialized {
            return Err(CoreError::Conflict("Lifecycle already started"));
        }
        self.state = LifecycleState::Running;
        Ok(())
    }

    pub fn shutdown(&mut self) -> Result<(), CoreError> {
        if self.state != LifecycleState::Running {
            return Err(CoreError::Conflict("Lifecycle is not running"));
        }
        self.state = LifecycleState::ShuttingDown;
        self.state = LifecycleState::Stopped;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_prevents_double_start_and_double_shutdown() {
        let mut lc = AppLifecycle::new();
        assert_eq!(lc.state(), LifecycleState::Uninitialized);
        lc.start().expect("start");
        assert!(lc.start().is_err());
        lc.shutdown().expect("shutdown");
        assert_eq!(lc.state(), LifecycleState::Stopped);
        assert!(lc.shutdown().is_err());
    }
}
