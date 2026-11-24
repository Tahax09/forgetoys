// SPDX-License-Identifier: MIT
use crate::registry::{utility, Capability, CapabilityState, UtilityId};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

pub trait Instance: Send {
    fn stop(self: Box<Self>);
}

pub type Factory = fn(Cancellation) -> Result<Box<dyn Instance>, StartError>;

#[derive(Debug, Eq, PartialEq)]
pub enum StartError {
    Disabled,
    Unimplemented,
    Unavailable(Capability, CapabilityState),
    Initialization,
}

struct Active {
    cancellation: Cancellation,
    instance: Option<Box<dyn Instance>>,
}

impl Drop for Active {
    fn drop(&mut self) {
        self.cancellation.cancel();
        if let Some(instance) = self.instance.take() {
            instance.stop();
        }
    }
}

#[derive(Default)]
pub struct Runtime {
    enabled: BTreeSet<UtilityId>,
    capabilities: BTreeMap<Capability, CapabilityState>,
    factories: BTreeMap<UtilityId, Factory>,
    active: BTreeMap<UtilityId, Active>,
}

impl Runtime {
    pub fn with_factories(factories: impl IntoIterator<Item = (UtilityId, Factory)>) -> Self {
        Self {
            factories: factories.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn configure(&mut self, id: UtilityId, enabled: bool) {
        if enabled {
            self.enabled.insert(id);
        } else {
            self.enabled.remove(&id);
            self.active.remove(&id);
        }
    }

    pub fn set_capability(&mut self, capability: Capability, state: CapabilityState) {
        self.capabilities.insert(capability, state);
        if state != CapabilityState::Available {
            self.active
                .retain(|id, _| !utility(*id).required.contains(&capability));
        }
    }

    pub fn activate(&mut self, id: UtilityId) -> Result<(), StartError> {
        if !self.enabled.contains(&id) {
            return Err(StartError::Disabled);
        }
        let factory = self.factories.get(&id).ok_or(StartError::Unimplemented)?;
        for capability in utility(id).required {
            let state = self
                .capabilities
                .get(capability)
                .copied()
                .unwrap_or(CapabilityState::Unsupported);
            if state != CapabilityState::Available {
                return Err(StartError::Unavailable(*capability, state));
            }
        }
        if self.active.contains_key(&id) {
            return Ok(());
        }
        // The guard cancels partially planned work even if the factory returns an error.
        let mut active = Active {
            cancellation: Cancellation::default(),
            instance: None,
        };
        active.instance = Some(factory(active.cancellation.clone())?);
        self.active.insert(id, active);
        Ok(())
    }

    pub fn finish(&mut self, id: UtilityId) {
        self.active.remove(&id);
    }

    pub fn shutdown(&mut self) {
        self.active.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static EVENTS: RefCell<Vec<(bool, Cancellation)>> = const { RefCell::new(Vec::new()) };
    }

    struct Fixture(Cancellation);

    impl Instance for Fixture {
        fn stop(self: Box<Self>) {
            assert!(self.0.is_cancelled(), "cancel before cleanup");
            EVENTS.with_borrow_mut(|events| events.push((false, self.0.clone())));
        }
    }

    fn good(token: Cancellation) -> Result<Box<dyn Instance>, StartError> {
        EVENTS.with_borrow_mut(|events| events.push((true, token.clone())));
        Ok(Box::new(Fixture(token)))
    }

    fn broken(token: Cancellation) -> Result<Box<dyn Instance>, StartError> {
        EVENTS.with_borrow_mut(|events| events.push((true, token)));
        Err(StartError::Initialization)
    }

    #[test]
    fn preferences_are_lazy_and_resources_are_isolated_and_cancelled() {
        use UtilityId::*;
        let mut run = Runtime::with_factories([
            (BatchRename, good as Factory),
            (ImageResizer, good as Factory),
            (ColorPicker, broken as Factory),
        ]);
        run.configure(BatchRename, true);
        run.configure(ImageResizer, true);
        run.configure(ColorPicker, true);
        EVENTS.with_borrow(|events| assert!(events.is_empty()));
        assert_eq!(run.activate(Awake), Err(StartError::Disabled));
        assert_eq!(
            run.activate(BatchRename),
            Err(StartError::Unavailable(
                Capability::SelectedFiles,
                CapabilityState::Unsupported
            ))
        );
        run.set_capability(Capability::SelectedFiles, CapabilityState::Available);
        run.set_capability(Capability::ManualColorEntry, CapabilityState::Available);
        run.activate(BatchRename).unwrap();
        run.activate(BatchRename).unwrap();
        run.activate(ImageResizer).unwrap();
        assert_eq!(run.activate(ColorPicker), Err(StartError::Initialization));
        EVENTS.with_borrow(|events| {
            assert_eq!(events.len(), 3);
            assert!(events[2].1.is_cancelled());
        });
        run.configure(BatchRename, false);
        EVENTS.with_borrow(|events| assert!(!events[1].1.is_cancelled()));
        run.set_capability(Capability::SelectedFiles, CapabilityState::Denied);
        assert_eq!(
            run.activate(ImageResizer),
            Err(StartError::Unavailable(
                Capability::SelectedFiles,
                CapabilityState::Denied
            ))
        );
        run.set_capability(Capability::SelectedFiles, CapabilityState::Available);
        run.activate(ImageResizer).unwrap();
        run.shutdown();
        run.shutdown();
        EVENTS.with_borrow(|events| {
            assert_eq!(events.iter().filter(|(start, _)| !start).count(), 3);
            assert!(events.iter().all(|(_, token)| token.is_cancelled()));
        });
    }
}
