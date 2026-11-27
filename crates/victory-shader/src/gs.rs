//! The rings of a legacy on-chip geometry program (`HwStage::Gs`), traced
//! so the program can run as a host geometry shader.
//!
//! On the console the GS half of a merged ES-GS wave reads its triangle's
//! three vertices from the ES-to-GS ring in LDS, at byte offsets the
//! hardware hands it in v0 (vertex 0 in bits 0-15, vertex 1 in bits 16-31)
//! and v1 (vertex 2 in bits 0-15), in dwords: the code shifts each left by
//! two. Each `ds_read` then names a dword of that vertex's item by its
//! immediate offset: row `d / 4`, channel `d % 4` of the export stage's
//! outputs. The vertices it emits go to the GS-to-VS ring, also in LDS: one
//! item per lane at `factor * lane + base` bytes (`v_mad_u32_u24`, the base
//! from a dword the driver keeps, `s_load_dword` from user data 0-1), vertex
//! `k` at dwords `k * vertex_dwords..` of the item, each `s_sendmsg GS_OP_EMIT`
//! sending the next vertex. A copy shader reads the ring back after the wave
//! is done and exports the vertices.
//!
//! On the host a geometry shader invocation is one primitive: ring reads
//! become input loads by vertex ([`Rings::reads`]), ring writes go to an
//! item of the invocation's own and each emit stores the vertex it sends
//! ([`Rings::emits`]) as the outputs. The base dword the driver keeps then
//! feeds nothing, and its load ([`Rings::base_loads`]) is left out.
//!
//! Every ring address must trace to one of those forms; anything else is a
//! refusal with its reason, never a guess.

use std::collections::{HashMap, HashSet};

use crate::ShaderError;
use crate::gfx10::{Fields, Operand};
use crate::ir::{Inst, Program, Reg, Value};

/// A block and an instruction in it.
pub type Site = (usize, usize);

/// `s_sendmsg` message ids and GS operations (bits 0-3; 4-5; stream 8-9).
const MSG_GS: u16 = 2;
const MSG_GS_DONE: u16 = 3;
const GS_OP_NOP: u16 = 0;
const GS_OP_CUT: u16 = 1;
const GS_OP_EMIT: u16 = 2;
const GS_OP_EMIT_CUT: u16 = 3;

/// What a geometry program's ring accesses and messages are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rings {
    /// ES-to-GS ring reads: the vertex of the triangle (0-2) whose item the
    /// address is the start of; the dword is the instruction's offset.
    pub reads: HashMap<Site, u8>,
    /// GS-to-VS ring writes, with the vertices emitted before them: the
    /// dword in the invocation's item is the instruction's offset.
    pub writes: HashMap<Site, u32>,
    /// `GS_OP_EMIT` (and `GS_OP_EMIT_CUT`) messages: the vertex each sends.
    pub emits: HashMap<Site, u32>,
    /// `GS_OP_CUT` (and `GS_OP_EMIT_CUT`) messages: the strip ends there.
    pub cuts: HashSet<Site>,
    /// The bytes of one lane's item in the GS-to-VS ring, as the code
    /// computes the addresses (one factor for every write).
    pub item_bytes: u32,
    /// Scalar loads whose dwords only feed the GS-to-VS ring's base.
    pub base_loads: HashSet<Site>,
}

/// An operand's source: a constant or an SSA value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Term {
    Const(u32),
    Val(Value),
}

/// A value as bits of one input VGPR: bit `i` is bit `bits[i]` of `v<input>`
/// on entry, or 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sym {
    Const(u32),
    Bits { input: u8, bits: [Option<u8>; 32] },
}

struct Tracer<'a> {
    p: &'a Program,
    defs: HashMap<Value, Site>,
    inputs: HashMap<Value, Reg>,
    /// Readers of each value: instructions, or `None` for a phi.
    uses: HashMap<Value, Vec<Option<Site>>>,
}

fn fail(offset: usize, what: &'static str) -> ShaderError {
    ShaderError::Unsupported { offset, what }
}

impl<'a> Tracer<'a> {
    fn new(p: &'a Program) -> Self {
        let mut defs = HashMap::new();
        let mut uses: HashMap<Value, Vec<Option<Site>>> = HashMap::new();
        for (b, block) in p.blocks.iter().enumerate() {
            for phi in &block.phis {
                for &a in &phi.args {
                    uses.entry(a).or_default().push(None);
                }
            }
            for (i, inst) in block.insts.iter().enumerate() {
                for &(_, v) in &inst.writes {
                    defs.insert(v, (b, i));
                }
                for &(_, v) in &inst.reads {
                    uses.entry(v).or_default().push(Some((b, i)));
                }
            }
        }
        let inputs = p.inputs.iter().map(|&(r, v)| (v, r)).collect();
        Tracer {
            p,
            defs,
            inputs,
            uses,
        }
    }

    fn inst(&self, (b, i): Site) -> &'a Inst {
        &self.p.blocks[b].insts[i]
    }

    fn def(&self, v: Value) -> Option<(Site, &'a Inst)> {
        self.defs.get(&v).map(|&s| (s, self.inst(s)))
    }

    /// The operand's source, as `inst` reads it.
    fn term(inst: &Inst, op: &Operand) -> Option<Term> {
        match *op {
            Operand::Scalar { code, dwords: 1 } => inst.read(Reg::S(code)).map(Term::Val),
            Operand::Vector { reg, dwords: 1 } => inst.read(Reg::V(reg)).map(Term::Val),
            Operand::Const(c @ 128..=192) => Some(Term::Const(u32::from(c - 128))),
            Operand::Const(c @ 193..=208) => Some(Term::Const((-i32::from(c - 192)) as u32)),
            Operand::Literal(x) => Some(Term::Const(x)),
            _ => None,
        }
    }

    /// A vector instruction's sources if it has no modifier that changes
    /// them other than SDWA source selects (returned per source).
    fn plain_valu(inst: &Inst) -> Option<(&[Operand], [u8; 2])> {
        let Fields::Valu(f) = &inst.fields else {
            return None;
        };
        if f.neg != 0 || f.abs != 0 || f.clamp || f.omod != 0 || f.dpp.is_some() || f.opsel != 0 {
            return None;
        }
        let sel = match f.sdwa {
            None => [6, 6],
            Some(s) if s.dst_sel == 6 && s.sext == 0 => s.src_sel,
            Some(_) => return None,
        };
        Some((&f.src, sel))
    }

    fn sym_term(&self, t: Term, depth: u32) -> Option<Sym> {
        match t {
            Term::Const(c) => Some(Sym::Const(c)),
            Term::Val(v) => self.sym(v, depth),
        }
    }

    /// `v` as bits of an input VGPR, if the code only moves, shifts, masks
    /// and selects them.
    fn sym(&self, v: Value, depth: u32) -> Option<Sym> {
        if depth > 16 {
            return None;
        }
        if let Some(&reg) = self.inputs.get(&v) {
            return match reg {
                Reg::V(n) => Some(Sym::Bits {
                    input: n,
                    bits: std::array::from_fn(|i| Some(i as u8)),
                }),
                _ => None,
            };
        }
        let (_, inst) = self.def(v)?;
        let name = inst.name();
        if name == "s_mov_b32" {
            let Fields::Sop { src, .. } = &inst.fields else {
                return None;
            };
            return self.sym_term(Self::term(inst, src.first()?)?, depth + 1);
        }
        let (src, sel) = Self::plain_valu(inst)?;
        let get = |k: usize| -> Option<Sym> {
            let s = self.sym_term(Self::term(inst, src.get(k)?)?, depth + 1)?;
            select(s, *sel.get(k).unwrap_or(&6))
        };
        match name {
            "v_mov_b32" => get(0),
            "v_lshlrev_b32" => shift(get(1)?, get(0)?, true),
            "v_lshrrev_b32" => shift(get(1)?, get(0)?, false),
            "v_and_b32" => match (get(0)?, get(1)?) {
                (Sym::Const(m), s) | (s, Sym::Const(m)) => Some(mask(s, m)),
                _ => None,
            },
            "v_bfe_u32" => {
                let (Sym::Const(at), Sym::Const(n)) = (get(1)?, get(2)?) else {
                    return None;
                };
                let (at, n) = (at & 31, n & 31);
                let low = shift(get(0)?, Sym::Const(at), false)?;
                Some(mask(low, if n == 0 { 0 } else { u32::MAX >> (32 - n) }))
            }
            _ => None,
        }
    }

    /// The triangle vertex whose ES-to-GS item starts at the byte address
    /// `v`: the low or high half of v0, or the low half of v1, times 4.
    fn vertex(&self, v: Value) -> Option<u8> {
        let Sym::Bits { input, bits } = self.sym(v, 0)? else {
            return None;
        };
        let low = bits[2]?;
        let field = bits[..2].iter().all(Option::is_none)
            && (0..16).all(|i| bits[2 + i] == Some(low + i as u8))
            && bits[18..].iter().all(Option::is_none);
        match (field, input, low) {
            (true, 0, 0) => Some(0),
            (true, 0, 16) => Some(1),
            (true, 1, 0) => Some(2),
            _ => None,
        }
    }

    /// Whether `v` is the lane's number in its wave (`v_mbcnt` of all ones).
    fn lane(&self, v: Value) -> bool {
        let Some((_, inst)) = self.def(v) else {
            return false;
        };
        let Some((src, [6, 6])) = Self::plain_valu(inst) else {
            return false;
        };
        let t = |k: usize| src.get(k).and_then(|o| Self::term(inst, o));
        match (inst.name(), t(0), t(1)) {
            ("v_mbcnt_lo_u32_b32", Some(Term::Const(u32::MAX)), Some(Term::Const(0))) => true,
            ("v_mbcnt_hi_u32_b32", Some(Term::Const(u32::MAX)), Some(Term::Val(lo))) => {
                self.def(lo).is_some_and(|(_, i)| {
                    i.name() == "v_mbcnt_lo_u32_b32" && {
                        let Some((s, [6, 6])) = Self::plain_valu(i) else {
                            return false;
                        };
                        let t = |k: usize| s.get(k).and_then(|o| Self::term(i, o));
                        t(0) == Some(Term::Const(u32::MAX)) && t(1) == Some(Term::Const(0))
                    }
                })
            }
            _ => false,
        }
    }

    /// A GS-to-VS ring write's address: `factor * lane + base` with `base`
    /// in an SGPR (the same in every lane). The factor, the instruction
    /// and the base.
    fn item_base(&self, v: Value) -> Option<(u32, Site, Value)> {
        let (site, inst) = self.def(v)?;
        if inst.name() != "v_mad_u32_u24" {
            return None;
        }
        let (src, [6, 6]) = Self::plain_valu(inst)? else {
            return None;
        };
        let [a, b, Operand::Scalar { .. }] = src else {
            return None;
        };
        let Term::Val(base) = Self::term(inst, &src[2])? else {
            return None;
        };
        let (a, b) = (Self::term(inst, a)?, Self::term(inst, b)?);
        let factor = match (a, b) {
            (Term::Const(k), Term::Val(l)) | (Term::Val(l), Term::Const(k)) if self.lane(l) => k,
            _ => return None,
        };
        Some((factor, site, base))
    }

    /// The scalar instructions `base` is computed with, and the scalar
    /// loads among their sources.
    fn base_chain(&self, base: Value, chain: &mut HashSet<Site>, loads: &mut HashSet<Site>) {
        let mut work = vec![base];
        let mut seen = HashSet::new();
        while let Some(v) = work.pop() {
            if !seen.insert(v) {
                continue;
            }
            let Some((site, inst)) = self.def(v) else {
                continue;
            };
            match &inst.fields {
                Fields::Smem { .. } if inst.name().starts_with("s_load_dword") => {
                    loads.insert(site);
                }
                Fields::Sop { .. } => {
                    chain.insert(site);
                    work.extend(inst.reads.iter().map(|r| r.1));
                }
                _ => {}
            }
        }
    }
}

/// `s` with an SDWA source select applied (0-3 a byte, 4-5 a word, 6 all).
fn select(s: Sym, sel: u8) -> Option<Sym> {
    let (at, n) = match sel {
        0..=3 => (8 * u32::from(sel), 8),
        4 | 5 => (16 * u32::from(sel - 4), 16),
        6 => return Some(s),
        _ => return None,
    };
    let low = shift(s, Sym::Const(at), false)?;
    Some(mask(low, (1u32 << n) - 1))
}

/// `s` shifted by the constant `by` (its low five bits), left or right.
fn shift(s: Sym, by: Sym, left: bool) -> Option<Sym> {
    let Sym::Const(by) = by else {
        return None;
    };
    let by = (by & 31) as usize;
    Some(match s {
        Sym::Const(c) => Sym::Const(if left { c << by } else { c >> by }),
        Sym::Bits { input, bits } => Sym::Bits {
            input,
            bits: std::array::from_fn(|i| {
                if left {
                    i.checked_sub(by).and_then(|j| bits[j])
                } else {
                    bits.get(i + by).copied().flatten()
                }
            }),
        },
    })
}

fn mask(s: Sym, m: u32) -> Sym {
    match s {
        Sym::Const(c) => Sym::Const(c & m),
        Sym::Bits { input, bits } => Sym::Bits {
            input,
            bits: std::array::from_fn(|i| bits[i].filter(|_| m >> i & 1 != 0)),
        },
    }
}

/// Traces the rings of the geometry program `p` (module notes).
pub fn rings(p: &Program) -> Result<Rings, ShaderError> {
    let t = Tracer::new(p);
    let mut out = Rings::default();
    let mut bases: Vec<(Site, Value)> = Vec::new();
    // Ring accesses.
    for (b, block) in p.blocks.iter().enumerate() {
        for (i, inst) in block.insts.iter().enumerate() {
            let Fields::Ds { addr, gds, .. } = &inst.fields else {
                continue;
            };
            let offset = inst.machine.offset;
            let name = inst.name();
            let plain = |rest: &str| {
                rest.starts_with('2') || matches!(rest, "_b32" | "_b64" | "_b96" | "_b128")
            };
            let address = || {
                addr.as_ref()
                    .and_then(|a| Tracer::term(inst, a))
                    .and_then(|a| match a {
                        Term::Val(v) => Some(v),
                        Term::Const(_) => None,
                    })
            };
            if *gds {
                return Err(fail(offset, "GDS in a geometry program"));
            }
            if let Some(rest) = name.strip_prefix("ds_read") {
                if !plain(rest) {
                    return Err(fail(offset, "a geometry program's ring read of bytes or halves"));
                }
                let vertex = address()
                    .and_then(|a| t.vertex(a))
                    .ok_or(fail(offset, "a ring read whose address is no vertex of the triangle"))?;
                out.reads.insert((b, i), vertex);
            } else if let Some(rest) = name.strip_prefix("ds_write") {
                if !plain(rest) {
                    return Err(fail(offset, "a geometry program's ring write of bytes or halves"));
                }
                let (factor, mad, base) = address()
                    .and_then(|a| t.item_base(a))
                    .ok_or(fail(offset, "a ring write whose address is no lane's item"))?;
                if out.item_bytes != 0 && out.item_bytes != factor {
                    return Err(fail(offset, "ring writes with items of two sizes"));
                }
                out.item_bytes = factor;
                if !bases.contains(&(mad, base)) {
                    bases.push((mad, base));
                }
                out.writes.insert((b, i), 0);
            } else {
                return Err(fail(offset, "an LDS operation in a geometry program other than ring reads and writes"));
            }
        }
    }
    // The ring base only feeds the write addresses: the loads it is
    // computed from can go.
    let mut chain = HashSet::new();
    let mut loads = HashSet::new();
    for &(_, base) in &bases {
        t.base_chain(base, &mut chain, &mut loads);
    }
    let mads: HashSet<Site> = bases.iter().map(|b| b.0).collect();
    for &site in chain.iter().chain(&loads) {
        let inst = t.inst(site);
        for &(_, v) in &inst.writes {
            let only_base = t.uses.get(&v).into_iter().flatten().all(|u| {
                u.is_some_and(|u| chain.contains(&u) || mads.contains(&u))
            });
            if !only_base {
                return Err(fail(inst.machine.offset, "a GS-VS ring base that feeds more than ring addresses"));
            }
        }
    }
    for &mad in &mads {
        let inst = t.inst(mad);
        let addr_only = inst.writes.iter().all(|&(_, v)| {
            t.uses.get(&v).into_iter().flatten().all(|u| {
                let Some(u) = *u else {
                    return false;
                };
                let user = t.inst(u);
                out.writes.contains_key(&u)
                    && match &user.fields {
                        Fields::Ds { addr: Some(Operand::Vector { reg, .. }), data, .. } => {
                            user.read(Reg::V(*reg)) == Some(v)
                                && data.iter().all(|d| Tracer::term(user, d) != Some(Term::Val(v)))
                        }
                        _ => false,
                    }
            })
        });
        if !addr_only {
            return Err(fail(inst.machine.offset, "a GS-VS ring address used as more than an address"));
        }
    }
    out.base_loads = loads;
    // Emits: which vertex each sends, the same on every path.
    let order = crate::ir::reverse_postorder(&p.blocks);
    let mut rank = vec![usize::MAX; p.blocks.len()];
    for (n, &b) in order.iter().enumerate() {
        rank[b] = n;
    }
    let mut at_entry: Vec<Option<u32>> = vec![None; p.blocks.len()];
    let mut messages = false;
    let mut looped = false;
    for &b in &order {
        let block = &p.blocks[b];
        let mut count = if b == 0 { Some(0) } else { None };
        for &q in &block.preds {
            if rank[q] >= rank[b] {
                looped = true;
                continue;
            }
            let Some(n) = emitted_by_end(&at_entry, q, p, &out) else {
                continue;
            };
            match count {
                Some(c) if c != n => {
                    return Err(fail(block.offset, "GS emits that differ by path"));
                }
                _ => count = Some(n),
            }
        }
        let mut count = count.unwrap_or(0);
        at_entry[b] = Some(count);
        for (i, inst) in block.insts.iter().enumerate() {
            let offset = inst.machine.offset;
            if out.writes.contains_key(&(b, i)) {
                out.writes.insert((b, i), count);
            }
            match inst.name() {
                "s_sendmsghalt" => return Err(fail(offset, "s_sendmsghalt in a geometry program")),
                "s_sendmsg" => {}
                _ => continue,
            }
            let Fields::Sopp { imm } = inst.fields else {
                return Err(fail(offset, "an s_sendmsg without its message"));
            };
            let (msg, op, stream) = (imm & 0xF, imm >> 4 & 3, imm >> 8 & 3);
            match (msg, op) {
                (MSG_GS_DONE, GS_OP_NOP) => {}
                (MSG_GS, _) if stream != 0 => {
                    return Err(fail(offset, "a GS emit to a stream other than 0"));
                }
                (MSG_GS, GS_OP_EMIT | GS_OP_EMIT_CUT) => {
                    messages = true;
                    out.emits.insert((b, i), count);
                    count += 1;
                    if op == GS_OP_EMIT_CUT {
                        out.cuts.insert((b, i));
                    }
                }
                (MSG_GS, GS_OP_CUT) => {
                    messages = true;
                    out.cuts.insert((b, i));
                }
                _ => return Err(fail(offset, "a message in a geometry program other than emit, cut and done")),
            }
        }
    }
    if looped && messages {
        return Err(fail(0, "GS emits in a program with a loop"));
    }
    if !out.writes.is_empty() && out.emits.is_empty() {
        return Err(fail(0, "GS-VS ring writes and no emit"));
    }
    Ok(out)
}

/// The vertices emitted when block `q` (already walked) ends.
fn emitted_by_end(at_entry: &[Option<u32>], q: usize, p: &Program, out: &Rings) -> Option<u32> {
    let start = at_entry[q]?;
    let emitted = (0..p.blocks[q].insts.len())
        .filter(|&i| out.emits.contains_key(&(q, i)))
        .count() as u32;
    Some(start + emitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ring code of a title GS (`GS_VoxelizeGeneric`), cut down: the
    /// three vertices' item addresses from v0 and v1, the GS-VS ring base
    /// from the driver's dword, one read of each vertex and one write of
    /// each emitted vertex, emits, cut, done.
    fn program(patch: &[(usize, u32)]) -> Program {
        let mut words = vec![
            0xD765_0002, 0x0001_00C1, // 0x00 v_mbcnt_lo_u32_b32 v2, -1, 0
            0xF400_0000, 0xFA00_00B8, // 0x08 s_load_dword s0, s[0:1], 0xb8
            0x3406_0082, // 0x10 v_lshlrev_b32 v3, 2, v0
            0x3402_0282, // 0x14 v_lshlrev_b32 v1, 2, v1
            0xBE81_0382, // 0x18 s_mov_b32 s1, 2
            0xD766_0002, 0x0002_04C1, // 0x1c v_mbcnt_hi_u32_b32 v2, -1, v2
            0x3410_00F9, 0x0586_0601, // 0x24 v_lshlrev_b32 v8, s1, v0 src1_sel:WORD_1
            0x3614_06FF, 0x0003_FFFC, // 0x2c v_and_b32 v10, 0x3fffc, v3
            0x360C_02FF, 0x0003_FFFC, // 0x34 v_and_b32 v6, 0x3fffc, v1
            0xD8DC_0100, 0x0000_0006, // 0x3c ds_read2_b32 v[0:1], v6 offset1:1
            0xBF8C_C07F, // 0x44 s_waitcnt lgkmcnt(0)
            0x8F00_8800, // 0x48 s_lshl_b32 s0, s0, 8
            0x8100_0200, // 0x4c s_add_i32 s0, s0, s2
            0xD543_000C, 0x0002_04FF, 0x0000_00F0, // 0x50 v_mad_u32_u24 v12, 0xf0, v2, s0
            0xD8DC_0100, 0x0200_0008, // 0x5c ds_read2_b32 v[2:3], v8 offset1:1
            0xD8DC_0100, 0x0400_000A, // 0x64 ds_read2_b32 v[4:5], v10 offset1:1
            0xD838_0100, 0x0005_040C, // 0x6c ds_write2_b32 v12, v4, v5 offset1:1
            0xBF90_0022, // 0x74 s_sendmsg(MSG_GS, GS_OP_EMIT, 0)
            0xD838_1514, 0x0003_020C, // 0x78 ds_write2_b32 v12, v2, v3 offset0:20 offset1:21
            0xBF90_0022, // 0x80 s_sendmsg(MSG_GS, GS_OP_EMIT, 0)
            0xD838_2928, 0x0001_000C, // 0x84 ds_write2_b32 v12, v0, v1 offset0:40 offset1:41
            0xBF90_0022, // 0x8c s_sendmsg(MSG_GS, GS_OP_EMIT, 0)
            0xBF90_0012, // 0x90 s_sendmsg(MSG_GS, GS_OP_CUT, 0)
            0xBF8C_0000, // 0x94 s_waitcnt 0
            0xBF90_0003, // 0x98 s_sendmsg(MSG_GS_DONE, GS_OP_NOP)
            0xBF81_0000, // 0x9c s_endpgm
        ];
        for &(at, w) in patch {
            words[at / 4] = w;
        }
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        crate::ir::build(&code, true, 32).unwrap()
    }

    /// The instruction at byte `offset`.
    fn at(p: &Program, offset: usize) -> Site {
        for (b, block) in p.blocks.iter().enumerate() {
            if let Some(i) = block.insts.iter().position(|i| i.machine.offset == offset) {
                return (b, i);
            }
        }
        panic!("no instruction at {offset:#x}")
    }

    fn refusal(p: &Program) -> (usize, &'static str) {
        match rings(p) {
            Err(ShaderError::Unsupported { offset, what }) => (offset, what),
            other => panic!("not refused: {other:?}"),
        }
    }

    /// Reads name their vertex (v1 low, v0 high, v0 low: 2, 1, 0); writes
    /// and emits are numbered by the emits before them; the base load only
    /// feeds the write addresses.
    #[test]
    fn traces_the_title_rings() {
        let p = program(&[]);
        let r = rings(&p).unwrap();
        let reads: HashMap<Site, u8> = [(0x3c, 2), (0x5c, 1), (0x64, 0)].map(|(o, v)| (at(&p, o), v)).into();
        assert_eq!(r.reads, reads);
        let writes: HashMap<Site, u32> = [(0x6c, 0), (0x78, 1), (0x84, 2)].map(|(o, n)| (at(&p, o), n)).into();
        assert_eq!(r.writes, writes);
        let emits: HashMap<Site, u32> = [(0x74, 0), (0x80, 1), (0x8c, 2)].map(|(o, n)| (at(&p, o), n)).into();
        assert_eq!(r.emits, emits);
        assert_eq!(r.cuts, HashSet::from([at(&p, 0x90)]));
        assert_eq!(r.item_bytes, 0xF0);
        assert_eq!(r.base_loads, HashSet::from([at(&p, 0x08)]));
    }

    /// An address that is not a whole 16-bit half of v0 or v1 times four,
    /// or the high half of v1, is no vertex: refused, not guessed.
    #[test]
    fn refuses_reads_that_are_no_vertex() {
        // v_and_b32 v6, 0x3fff8, v1: a bit of the offset lost.
        let p = program(&[(0x38, 0x0003_FFF8)]);
        assert_eq!(refusal(&p), (0x3c, "a ring read whose address is no vertex of the triangle"));
        // v_lshlrev_b32 v8, s1, v1 src1_sel:WORD_1: v1's high half.
        let p = program(&[(0x28, 0x0586_0601 & !0xFF | 0x01), (0x24, 0x3410_02F9)]);
        assert_eq!(refusal(&p), (0x5c, "a ring read whose address is no vertex of the triangle"));
    }

    /// A ring base that also feeds something else keeps its load: refused.
    #[test]
    fn refuses_a_base_used_elsewhere() {
        // s_waitcnt at 0x44 becomes s_mov_b32 s5, s0: a second use of the
        // loaded dword.
        let p = program(&[(0x44, 0xBE85_0300)]);
        assert_eq!(refusal(&p), (0x08, "a GS-VS ring base that feeds more than ring addresses"));
    }

    /// A write whose address is not the lane's item (here v6, a vertex's
    /// ES-to-GS item) is refused.
    #[test]
    fn refuses_writes_off_the_item() {
        // ds_write2_b32 v6, v4, v5 offset1:1
        let p = program(&[(0x70, 0x0005_0406)]);
        assert_eq!(refusal(&p), (0x6c, "a ring write whose address is no lane's item"));
    }
}
