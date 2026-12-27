//! Graded agent access to a person's objects: whether an agent may learn an
//! object exists, read its allow-listed metadata, one fragment, all of it, or
//! change it, and separately whether what it reads may go to an external
//! model. A person lowers an agent's default per kind, sets one object's
//! standing level, or approves an agent's request for one task; every
//! refusal is logged without content. Policy lives in [`policy::decide`].
pub mod contents;
pub mod models;
pub mod policy;
pub mod ports;
pub mod service;
