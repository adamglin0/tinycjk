use std::collections::HashMap;

pub const MAGIC2: &[u8; 5] = b"TCJK2";

struct Reader<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn new(d: &'a [u8]) -> Self {
        Self { d, p: 0 }
    }
    fn u8(&mut self) -> Result<u8, i32> {
        if self.p >= self.d.len() {
            return Err(-10);
        }
        let v = self.d[self.p];
        self.p += 1;
        Ok(v)
    }
    fn u16_le(&mut self) -> Result<u16, i32> {
        if self.p + 2 > self.d.len() {
            return Err(-11);
        }
        let v = u16::from_le_bytes([self.d[self.p], self.d[self.p + 1]]);
        self.p += 2;
        Ok(v)
    }
    fn f32_le(&mut self) -> Result<f32, i32> {
        if self.p + 4 > self.d.len() {
            return Err(-12);
        }
        let v = f32::from_le_bytes([
            self.d[self.p],
            self.d[self.p + 1],
            self.d[self.p + 2],
            self.d[self.p + 3],
        ]);
        self.p += 4;
        Ok(v)
    }
    fn varint(&mut self) -> Result<usize, i32> {
        let mut v: usize = 0;
        let mut sh: u32 = 0;
        loop {
            let b = self.u8()?;
            v |= ((b & 0x7f) as usize) << sh;
            sh += 7;
            if (b & 0x80) == 0 {
                return Ok(v);
            }
            if sh > 35 {
                return Err(-13);
            }
        }
    }
}

fn f16_to_f64(bits: u16) -> f64 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1f) as i32;
    let frac = (bits & 0x3ff) as u32;
    let val = if exp == 0 {
        if frac == 0 {
            0.0
        } else {
            (frac as f64) * 2.0_f64.powi(-24)
        }
    } else if exp == 31 {
        if frac == 0 {
            f64::INFINITY
        } else {
            f64::NAN
        }
    } else {
        (1.0 + (frac as f64) / 1024.0) * 2.0_f64.powi(exp - 15)
    };
    if sign != 0 { -val } else { val }
}

#[derive(Clone)]
pub enum Node {
    Leaf(usize),
    Op(u8, Vec<Node>),
}

struct Layer {
    rows: usize,
    cols: usize,
    w: Vec<f64>, // rows * cols, row-major
    b: Vec<f64>, // cols
}

struct TreeInfo {
    strokes: usize,
    aspect: f64,
    composite: bool,
}

pub struct TinyCjkModel {
    components: Vec<Vec<Vec<(u8, u8)>>>,
    aspects: Vec<f64>,
    chars: HashMap<u32, ([f64; 4], Node)>,
    choice_residual: [bool; 12],
    prior: [[[f64; 4]; 3]; 12],
    mean: Vec<f64>,
    scale: Vec<f64>,
    layers: Vec<Layer>,
    variants: HashMap<(usize, u8, u8), usize>,
    boxfix: HashMap<u32, Vec<Vec<[f64; 4]>>>,
}

impl TinyCjkModel {
    pub fn from_bytes(data: &[u8]) -> Result<Self, i32> {
        if data.len() < 5 || &data[0..5] != MAGIC2 {
            return Err(-1);
        }
        let raw = &data[5..];
        let mut p = 0usize;
        let mut secs: Vec<&[u8]> = Vec::new();
        while p < raw.len() {
            if p + 4 > raw.len() {
                return Err(-2);
            }
            let n = u32::from_le_bytes([raw[p], raw[p + 1], raw[p + 2], raw[p + 3]]) as usize;
            p += 4;
            if p + n > raw.len() {
                return Err(-3);
            }
            secs.push(&raw[p..p + n]);
            p += n;
        }
        if secs.len() < 5 {
            return Err(-4);
        }

        // sec[1]: component library
        let (components, aspects) = Self::load_lib(secs[1])?;
        // sec[2]: character table
        let chars = Self::load_table(secs[2])?;
        // sec[3]: layout model
        let (choice_residual, prior, mean, scale, layers) = Self::load_model(secs[3])?;
        // sec[4]: positional variants
        let variants = Self::load_variants(secs[4])?;
        // sec[5]: optional boxfix
        let boxfix = if secs.len() > 5 && !secs[5].is_empty() {
            Self::load_boxfix(secs[5], &chars)?
        } else {
            HashMap::new()
        };

        Ok(Self {
            components,
            aspects,
            chars,
            choice_residual,
            prior,
            mean,
            scale,
            layers,
            variants,
            boxfix,
        })
    }

    pub fn char_count(&self) -> usize {
        self.chars.len()
    }

    pub fn has_char(&self, cp: u32) -> bool {
        self.chars.contains_key(&cp)
    }

    fn load_lib(lib: &[u8]) -> Result<(Vec<Vec<Vec<(u8, u8)>>>, Vec<f64>), i32> {
        let mut r = Reader::new(lib);
        let n = r.varint()?;
        let mut components = Vec::with_capacity(n);
        for _ in 0..n {
            let ns = r.varint()?;
            let mut strokes = Vec::with_capacity(ns);
            for _ in 0..ns {
                let npt = r.varint()?;
                let mut pts = Vec::with_capacity(npt);
                for _ in 0..npt {
                    let x = r.u8()?;
                    let y = r.u8()?;
                    pts.push((x, y));
                }
                strokes.push(pts);
            }
            components.push(strokes);
        }
        let la0 = 0.02_f64.ln();
        let la1 = 50.0_f64.ln();
        let mut aspects = Vec::with_capacity(n);
        for _ in 0..n {
            let q = r.u8()? as f64;
            aspects.push((la0 + (q / 255.0) * (la1 - la0)).exp());
        }
        Ok((components, aspects))
    }

    fn read_tree(r: &mut Reader) -> Result<Node, i32> {
        if r.p >= r.d.len() {
            return Err(-20);
        }
        let b = r.d[r.p];
        if b < 12 {
            r.p += 1;
            let arity = if b == 2 || b == 3 { 3 } else { 2 };
            let mut kids = Vec::with_capacity(arity);
            for _ in 0..arity {
                kids.push(Self::read_tree(r)?);
            }
            Ok(Node::Op(b, kids))
        } else {
            let idx = r.varint()? - 12;
            Ok(Node::Leaf(idx))
        }
    }

    fn load_table(table: &[u8]) -> Result<HashMap<u32, ([f64; 4], Node)>, i32> {
        let mut r = Reader::new(table);
        let n = r.varint()?;
        let mut chars = HashMap::with_capacity(n);
        let mut prev = 0u32;
        for _ in 0..n {
            let cp = prev + (r.varint()? as u32);
            prev = cp;
            let bb = [
                r.u8()? as f64 * 4.0 - 128.0,
                r.u8()? as f64 * 4.0 - 128.0,
                r.u8()? as f64 * 4.0 - 128.0,
                r.u8()? as f64 * 4.0 - 128.0,
            ];
            let tree = Self::read_tree(&mut r)?;
            chars.insert(cp, (bb, tree));
        }
        Ok(chars)
    }

    fn load_model(
        m: &[u8],
    ) -> Result<([bool; 12], [[[f64; 4]; 3]; 12], Vec<f64>, Vec<f64>, Vec<Layer>), i32> {
        let mut r = Reader::new(m);
        let mut choice = [false; 12];
        for i in 0..12 {
            choice[i] = r.u8()? != 0;
        }
        let mut prior = [[[0.0_f64; 4]; 3]; 12];
        for op in 0..12 {
            for slot in 0..3 {
                for c in 0..4 {
                    prior[op][slot][c] = f16_to_f64(r.u16_le()?);
                }
            }
        }
        let nl = r.u8()? as usize;
        let nf = r.u16_le()? as usize;
        let mut mean = Vec::with_capacity(nf);
        for _ in 0..nf {
            mean.push(r.f32_le()? as f64);
        }
        let mut scale = Vec::with_capacity(nf);
        for _ in 0..nf {
            scale.push(r.f32_le()? as f64);
        }
        let mut layers = Vec::with_capacity(nl);
        for _ in 0..nl {
            let rows = r.u16_le()? as usize;
            let cols = r.u16_le()? as usize;
            let s = r.f32_le()? as f64;
            let mut w = Vec::with_capacity(rows * cols);
            for _ in 0..(rows * cols) {
                let q = r.u8()? as i8;
                w.push((q as f64) * s);
            }
            let mut b = Vec::with_capacity(cols);
            for _ in 0..cols {
                b.push(r.f32_le()? as f64);
            }
            layers.push(Layer { rows, cols, w, b });
        }
        Ok((choice, prior, mean, scale, layers))
    }

    fn load_variants(v: &[u8]) -> Result<HashMap<(usize, u8, u8), usize>, i32> {
        let mut r = Reader::new(v);
        let n = r.varint()?;
        let mut variants = HashMap::with_capacity(n);
        for _ in 0..n {
            let base = r.varint()?;
            let op = r.u8()?;
            let ci = r.u8()?;
            let vi = r.varint()?;
            variants.insert((base, op, ci), vi);
        }
        Ok(variants)
    }

    fn collect_arities(node: &Node, out: &mut Vec<usize>) {
        if let Node::Op(_, kids) = node {
            out.push(kids.len());
            for k in kids {
                Self::collect_arities(k, out);
            }
        }
    }

    fn load_boxfix(
        x: &[u8],
        chars: &HashMap<u32, ([f64; 4], Node)>,
    ) -> Result<HashMap<u32, Vec<Vec<[f64; 4]>>>, i32> {
        let mut r = Reader::new(x);
        let n = r.varint()?;
        let mut boxfix = HashMap::with_capacity(n);
        let mut prev = 0u32;
        for _ in 0..n {
            let cp = prev + (r.varint()? as u32);
            prev = cp;
            let tree = match chars.get(&cp) {
                Some((_, t)) => t,
                None => return Err(-30),
            };
            let mut nodes = Vec::new();
            Self::collect_arities(tree, &mut nodes);
            let mut boxes = Vec::with_capacity(nodes.len());
            for nk in nodes {
                let mut rels = Vec::with_capacity(nk);
                for _ in 0..nk {
                    let b = [
                        r.u8()? as f64 / 255.0 * 1.6 - 0.3,
                        r.u8()? as f64 / 255.0 * 1.6 - 0.3,
                        r.u8()? as f64 / 255.0 * 1.6 - 0.3,
                        r.u8()? as f64 / 255.0 * 1.6 - 0.3,
                    ];
                    rels.push(b);
                }
                boxes.push(rels);
            }
            boxfix.insert(cp, boxes);
        }
        Ok(boxfix)
    }

    fn tree_info(&self, node: &Node) -> TreeInfo {
        match node {
            Node::Leaf(idx) => TreeInfo {
                strokes: self.components[*idx].len(),
                aspect: self.aspects[*idx],
                composite: false,
            },
            Node::Op(_, kids) => {
                let mut ns = 0usize;
                for k in kids {
                    ns += self.tree_info(k).strokes;
                }
                TreeInfo {
                    strokes: ns,
                    aspect: 1.0,
                    composite: true,
                }
            }
        }
    }

    fn predict(&self, feats: &[f64]) -> [f64; 4] {
        let nf = self.mean.len();
        let mut x = vec![0.0_f64; nf];
        for i in 0..nf {
            x[i] = (feats[i] - self.mean[i]) / self.scale[i];
        }
        let nl = self.layers.len();
        for (li, layer) in self.layers.iter().enumerate() {
            let mut out = layer.b.clone();
            for r in 0..layer.rows {
                let xr = x[r];
                let row_off = r * layer.cols;
                for c in 0..layer.cols {
                    out[c] += xr * layer.w[row_off + c];
                }
            }
            if li + 1 < nl {
                for v in &mut out {
                    if *v < 0.0 {
                        *v = 0.0;
                    }
                }
            }
            x = out;
        }
        [x[0], x[1], x[2], x[3]]
    }

    fn layout(&self, op: u8, kids: &[Node], depth: usize) -> Vec<[f64; 4]> {
        let n = kids.len();
        let op_idx = op as usize;
        let use_residual = self.choice_residual[op_idx];
        let mut boxes = Vec::with_capacity(n);

        if !use_residual {
            for k in 0..n {
                boxes.push(self.prior[op_idx][k]);
            }
            return boxes;
        }

        let infos: Vec<TreeInfo> = kids.iter().map(|k| self.tree_info(k)).collect();
        let mut sc = [0.0_f64; 3];
        let mut asp = [0.0_f64; 3];
        let mut comp = [0.0_f64; 3];
        let mut st_f = [0.0_f64; 3];
        let tot: f64 = infos.iter().map(|ki| ki.strokes as f64).sum::<f64>().max(1.0);
        for i in 0..n {
            sc[i] = (1.0 + infos[i].strokes as f64).ln();
            asp[i] = infos[i].aspect.clamp(0.02, 50.0).ln();
            comp[i] = if infos[i].composite { 1.0 } else { 0.0 };
            st_f[i] = infos[i].strokes as f64 / tot;
        }

        for k in 0..n {
            let mut feats = [0.0_f64; 36];
            feats[op_idx] = 1.0;
            feats[12 + k] = 1.0;
            let mut idx = 15;
            for i in 0..3 {
                if i < n {
                    feats[idx] = sc[i];
                    feats[idx + 1] = asp[i];
                    feats[idx + 2] = comp[i];
                    feats[idx + 3] = st_f[i];
                }
                idx += 4;
            }
            feats[27] = sc[k];
            feats[28] = asp[k];
            feats[29] = comp[k];
            feats[30] = st_f[k];
            for i in 0..3 {
                feats[31 + i] = if i < n { sc[k] - sc[i] } else { 0.0 };
            }
            feats[34] = n as f64;
            feats[35] = depth as f64;

            let pr = self.prior[op_idx][k];
            let d = self.predict(&feats);
            boxes.push([pr[0] + d[0], pr[1] + d[1], pr[2] + d[2], pr[3] + d[3]]);
        }
        boxes
    }

    pub fn assemble(&self, cp: u32) -> Option<Vec<Vec<(f64, f64)>>> {
        let (bb, tree) = self.chars.get(&cp)?;
        let fix = self.boxfix.get(&cp);
        let mut fix_i = 0usize;
        let mut strokes = Vec::new();
        self.emit(tree, *bb, &mut strokes, None, 0, fix, &mut fix_i);
        Some(strokes)
    }

    fn emit(
        &self,
        node: &Node,
        box_: [f64; 4],
        out: &mut Vec<Vec<(f64, f64)>>,
        slot: Option<(u8, u8)>,
        depth: usize,
        fix: Option<&Vec<Vec<[f64; 4]>>>,
        fix_i: &mut usize,
    ) {
        match node {
            Node::Leaf(base_idx) => {
                let mut idx = *base_idx;
                if let Some((op, ci)) = slot {
                    if let Some(&vi) = self.variants.get(&(idx, op, ci)) {
                        idx = vi;
                    }
                }
                let [x0, y0, x1, y1] = box_;
                let w = x1 - x0;
                let h = y1 - y0;
                for s in &self.components[idx] {
                    let mut pts = Vec::with_capacity(s.len());
                    for &(qx, qy) in s {
                        let x = x0 + (qx as f64 / 255.0) * w;
                        let y = y0 + (qy as f64 / 255.0) * h;
                        pts.push((x, y));
                    }
                    out.push(pts);
                }
            }
            Node::Op(op, kids) => {
                let rels: Vec<[f64; 4]> = if let Some(f) = fix {
                    let r = f[*fix_i].clone();
                    *fix_i += 1;
                    r
                } else {
                    self.layout(*op, kids, depth)
                };
                let [x0, y0, x1, y1] = box_;
                let w = x1 - x0;
                let h = y1 - y0;
                for (ci, (k, rb)) in kids.iter().zip(rels.iter()).enumerate() {
                    let bx0 = x0 + rb[0] * w;
                    let by0 = y0 + rb[1] * h;
                    let bx1 = x0 + rb[2] * w;
                    let by1 = y0 + rb[3] * h;
                    let cb = [bx0.min(bx1), by0.min(by1), bx0.max(bx1), by0.max(by1)];
                    self.emit(k, cb, out, Some((*op, ci as u8)), depth + 1, fix, fix_i);
                }
            }
        }
    }
}
