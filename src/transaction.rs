use crate::{
    data::ObjectId,
    error::*,
    object::{Object, Store},
    storage::StorageTransaction,
};

use std::{
    any::{Any, TypeId},
    cell::{Cell, Ref, RefCell, RefMut},
    collections::{HashMap, HashSet},
    marker::PhantomData,
    rc::Rc,
};

////////////////////////////////////////////////////////////////////////////////

pub struct Transaction<'a> {
    inner: Box<dyn StorageTransaction + 'a>,
    cache: RefCell<ObjectCache>,
    existing_tables: RefCell<HashSet<TypeId>>,
}

impl<'a> Transaction<'a> {
    pub(crate) fn new(inner: Box<dyn StorageTransaction + 'a>) -> Self {
        Self {
            inner,
            cache: RefCell::default(),
            existing_tables: RefCell::default(),
        }
    }

    fn table_exists<T: Object>(&self) -> Result<()> {
        let type_id = TypeId::of::<T>();
        let mut existing_tables = self.existing_tables.borrow_mut();
        if existing_tables.contains(&type_id) {
            return Ok(());
        }

        if !self.inner.table_exists(T::SCHEMA.table_name)? {
            self.inner.create_table(T::SCHEMA)?;
        }

        existing_tables.insert(type_id);
        Ok(())
    }

    pub fn create<T: Object>(&self, obj: T) -> Result<Tx<'_, T>> {
        self.table_exists::<T>()?;

        let id = self.inner.insert_row(T::SCHEMA, &obj.as_table_row())?;

        let node = Rc::new(GenericObjectNode {
            id,
            state: Cell::new(ObjectState::Clean),
            object: RefCell::new(obj),
        });

        self.cache.borrow_mut().add(node.clone());

        Ok(Tx {
            node,
            lifetime: PhantomData,
        })
    }

    pub fn get<T: Object>(&self, id: ObjectId) -> Result<Tx<'_, T>> {
        self.table_exists::<T>()?;

        if let Some(node) = self.cache.borrow().get::<T>(id) {
            if matches!(node.state.get(), ObjectState::Removed) {
                return Err(Error::NotFound(Box::new(NotFoundError {
                    object_id: id,
                    type_name: T::SCHEMA.type_name,
                })));
            }
            return Ok(Tx {
                node,
                lifetime: PhantomData,
            });
        }

        let row = self.inner.select_row(id, T::SCHEMA)?;

        let obj = T::from_table_row(row);
        let node = Rc::new(GenericObjectNode {
            id,
            state: Cell::new(ObjectState::Clean),
            object: RefCell::new(obj),
        });
        self.cache.borrow_mut().add(node.clone());

        Ok(Tx {
            node,
            lifetime: PhantomData,
        })
    }

    pub fn commit(self) -> Result<()> {
        for node in self.cache.borrow().iter_nodes() {
            let obj = node.object.borrow();
            match node.state.get() {
                ObjectState::Clean => (),
                ObjectState::Modified => {
                    self.inner
                        .update_row(node.id, obj.schema(), &obj.as_table_row())?;
                }
                ObjectState::Removed => {
                    self.inner.delete_row(node.id, obj.schema())?;
                }
            }
        }

        self.inner.commit().map(|_| ())
    }

    pub fn rollback(self) -> Result<()> {
        self.inner.rollback().map(|_| ())
    }
}

////////////////////////////////////////////////////////////////////////////////

#[derive(Clone, Copy)]
pub enum ObjectState {
    Clean,
    Modified,
    Removed,
}

struct GenericObjectNode<T: ?Sized> {
    id: ObjectId,
    state: Cell<ObjectState>,
    object: RefCell<T>,
}

type ObjectNode = GenericObjectNode<dyn Store>;

#[derive(Clone)]
pub struct Tx<'a, T> {
    node: Rc<ObjectNode>,
    lifetime: PhantomData<&'a T>,
}

impl<'a, T: Any> Tx<'a, T> {
    pub fn id(&self) -> ObjectId {
        self.node.id
    }

    pub fn state(&self) -> ObjectState {
        self.node.state.get()
    }

    pub fn borrow(&self) -> Ref<'_, T> {
        if matches!(self.state(), ObjectState::Removed) {
            panic!("cannot borrow a removed object");
        }
        Ref::map(self.node.object.borrow(), |node| {
            node.as_any().downcast_ref().unwrap()
        })
    }

    pub fn borrow_mut(&self) -> RefMut<'_, T> {
        match self.state() {
            ObjectState::Clean => self.node.state.set(ObjectState::Modified),
            ObjectState::Modified => (),
            ObjectState::Removed => panic!("cannot borrow a removed object"),
        }
        RefMut::map(self.node.object.borrow_mut(), |node| {
            node.as_mut_any().downcast_mut().unwrap()
        })
    }

    pub fn delete(self) {
        if self.node.object.try_borrow_mut().is_err() {
            panic!("cannot delete a borrowed object");
        }
        self.node.state.set(ObjectState::Removed);
    }
}

#[derive(Default)]
struct ObjectCache {
    objects: HashMap<(TypeId, ObjectId), Rc<ObjectNode>>,
}

impl ObjectCache {
    pub fn add(&mut self, node: Rc<ObjectNode>) {
        let object_id = node.id;
        let type_id = node.object.borrow().as_any().type_id();
        if self.objects.insert((type_id, object_id), node).is_some() {
            panic!("adding duplicate object to cache");
        }
    }

    pub fn get<T: Any>(&self, object_id: ObjectId) -> Option<Rc<ObjectNode>> {
        self.objects.get(&(TypeId::of::<T>(), object_id)).cloned()
    }

    pub fn iter_nodes(&self) -> impl Iterator<Item = &Rc<ObjectNode>> {
        self.objects.values()
    }
}
