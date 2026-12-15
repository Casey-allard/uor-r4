//! claude-536 stage 0 (D97 training-only).
//!
//! `block` holds one implementation of a Qwen3.6-35B-A3B decoder layer (Gated DeltaNet or gated
//! full attention, then the 256-expert MoE). [`block::Repl`] switches each replacement on or off:
//! with every switch off it is the bf16-weight reference in f32; with them on it is the converted
//! block (ternary weights, 8-bit activations, piecewise-linear gates, entmax-1.5 attention and
//! routing). One code path for both, so the reference check also checks the converted code.

pub mod block;
pub mod hopf;
pub mod pwl;
