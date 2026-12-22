//! TrueType 字体最小子集：解析 cmap / hmtx / glyf，只保留用到的字形。
//!
//! PDF「保留文字层」水印需要嵌入字体，但完整中文字体约 10 MB；这里按水印文字
//! 抽取所需字形（含复合字形依赖）重建 glyf / loca / hmtx，生成几十 KB 的子集。

use std::collections::{BTreeSet, HashMap};

const ARG_WORDS: u16 = 0x0001;
const SCALE: u16 = 0x0008;
const MORE: u16 = 0x0020;
const XY_SCALE: u16 = 0x0040;
const TWO_BY_TWO: u16 = 0x0080;

fn rd_u16(d: &[u8], o: usize) -> Option<u16> {
    let b = d.get(o..o + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn rd_i16(d: &[u8], o: usize) -> Option<i16> {
    rd_u16(d, o).map(|v| v as i16)
}

fn rd_u32(d: &[u8], o: usize) -> Option<u32> {
    let b = d.get(o..o + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// 字体度量与字形访问。
pub struct FontFace {
    data: Vec<u8>,
    tables: HashMap<[u8; 4], (usize, usize)>,
    pub units_per_em: u16,
    pub ascent: i16,
    pub descent: i16,
    pub bbox: [i16; 4],
    num_glyphs: u16,
    num_hmetrics: u16,
    loca_format: i16,
    hmtx: (usize, usize),
    loca: (usize, usize),
    glyf: (usize, usize),
    cmap: (usize, u16),
}

/// 子集化结果。
pub struct SubsetFont {
    /// 新的 TrueType 字体二进制
    pub data: Vec<u8>,
    /// 新字形 ID 到原字体 units 的 advance width
    pub widths: HashMap<u16, u16>,
    /// 新字形 ID 到 Unicode 字符（用于 PDF ToUnicode）
    pub to_unicode: HashMap<u16, char>,
    /// 字符到新字形 ID（缺字为 0）
    pub char_gid: HashMap<char, u16>,
}

impl FontFace {
    /// 解析 TrueType 字体（仅 glyf 轮廓）。
    pub fn parse(data: Vec<u8>) -> Result<Self, String> {
        if data.len() < 12 {
            return Err("字体文件过短".to_owned());
        }
        let ver = rd_u32(&data, 0).unwrap_or(0);
        if ver != 0x0001_0000 && ver != 0x7472_7565 {
            return Err("仅支持 TrueType 轮廓字体".to_owned());
        }
        let num_tables = rd_u16(&data, 4).ok_or("字体表头损坏")? as usize;
        if 12 + num_tables * 16 > data.len() {
            return Err("字体表目录越界".to_owned());
        }
        let mut tables: HashMap<[u8; 4], (usize, usize)> = HashMap::new();
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            let mut tag = [0u8; 4];
            tag.copy_from_slice(&data[rec..rec + 4]);
            let off = rd_u32(&data, rec + 8).unwrap_or(0) as usize;
            let len = rd_u32(&data, rec + 12).unwrap_or(0) as usize;
            if off <= data.len() && off.saturating_add(len) <= data.len() {
                tables.insert(tag, (off, len));
            }
        }
        let need = |tag: &[u8; 4]| -> Result<(usize, usize), String> {
            tables
                .get(tag)
                .copied()
                .ok_or_else(|| format!("字体缺少 {} 表", String::from_utf8_lossy(tag).trim()))
        };
        let head = need(b"head")?;
        let hhea = need(b"hhea")?;
        let maxp = need(b"maxp")?;
        let hmtx = need(b"hmtx")?;
        let loca = need(b"loca")?;
        let glyf = need(b"glyf")?;
        let cmap_tbl = need(b"cmap")?;
        let units_per_em = rd_u16(&data, head.0 + 18).ok_or("head 表损坏")?;
        if units_per_em == 0 {
            return Err("字体 unitsPerEm 为 0".to_owned());
        }
        let bbox = [
            rd_i16(&data, head.0 + 36).unwrap_or(0),
            rd_i16(&data, head.0 + 38).unwrap_or(0),
            rd_i16(&data, head.0 + 40).unwrap_or(0),
            rd_i16(&data, head.0 + 42).unwrap_or(0),
        ];
        let loca_format = rd_i16(&data, head.0 + 50).unwrap_or(0);
        let ascent = rd_i16(&data, hhea.0 + 4).unwrap_or(0);
        let descent = rd_i16(&data, hhea.0 + 6).unwrap_or(0);
        let num_hmetrics = rd_u16(&data, hhea.0 + 34).unwrap_or(0);
        let num_glyphs = rd_u16(&data, maxp.0 + 4).unwrap_or(0);
        let cmap = pick_cmap(&data, cmap_tbl.0).ok_or("字体缺少可用的 Unicode cmap")?;
        Ok(Self {
            data,
            tables,
            units_per_em,
            ascent,
            descent,
            bbox,
            num_glyphs,
            num_hmetrics,
            loca_format,
            hmtx,
            loca,
            glyf,
            cmap,
        })
    }

    #[cfg(test)]
    pub fn num_glyphs(&self) -> u16 {
        self.num_glyphs
    }

    /// 字符到原字体字形 ID（缺字返回 0）。
    pub fn glyph_id(&self, ch: char) -> u16 {
        let (sub, format) = self.cmap;
        if format == 12 {
            lookup12(&self.data, sub, ch as u32)
                .map(|g| g.min(u16::MAX as u32) as u16)
                .unwrap_or(0)
        } else {
            lookup4(&self.data, sub, ch)
        }
    }

    fn loca_offset(&self, gid: u16) -> Option<usize> {
        if gid > self.num_glyphs {
            return None;
        }
        let step = if self.loca_format == 0 { 2 } else { 4 };
        let off = self.loca.0.checked_add((gid as usize) * step)?;
        if self.loca_format == 0 {
            rd_u16(&self.data, off).map(|v| v as usize * 2)
        } else {
            rd_u32(&self.data, off).map(|v| v as usize)
        }
    }

    fn glyph_raw(&self, gid: u16) -> Result<&[u8], String> {
        let start = self.loca_offset(gid).ok_or("字形索引越界")?;
        let end = self.loca_offset(gid + 1).ok_or("字形索引越界")?;
        if end <= start {
            return Ok(&[]);
        }
        let base = self.glyf.0.checked_add(start).ok_or("字形偏移溢出")?;
        let len = end - start;
        if base + len > self.data.len() {
            return Err("字形数据越界".to_owned());
        }
        Ok(&self.data[base..base + len])
    }

    fn advance(&self, gid: u16) -> u16 {
        if self.num_hmetrics == 0 || self.hmtx.0 + self.hmtx.1 > self.data.len() {
            return 0;
        }
        let idx = gid.min(self.num_hmetrics - 1) as usize;
        rd_u16(&self.data, self.hmtx.0 + idx * 4).unwrap_or(0)
    }

    fn lsb(&self, gid: u16) -> i16 {
        if self.num_hmetrics == 0 || self.hmtx.0 + self.hmtx.1 > self.data.len() {
            return 0;
        }
        if gid < self.num_hmetrics {
            rd_i16(&self.data, self.hmtx.0 + gid as usize * 4 + 2).unwrap_or(0)
        } else {
            let n = (self.num_hmetrics - 1) as usize;
            let extra = gid as usize - self.num_hmetrics as usize;
            let off = self.hmtx.0 + n * 4 + 2 + extra * 2;
            rd_i16(&self.data, off).unwrap_or(0)
        }
    }

    /// 复合字形的组件列表：(glyphIndex 字段在字形数据中的偏移, 组件字形 ID)
    fn components(&self, gid: u16) -> Vec<(usize, u16)> {
        let mut out = Vec::new();
        if let Ok(raw) = self.glyph_raw(gid) {
            if raw.len() >= 10 && rd_i16(raw, 0).unwrap_or(0) < 0 {
                let mut p = 10usize;
                loop {
                    if p + 4 > raw.len() {
                        break;
                    }
                    let flags = rd_u16(raw, p).unwrap_or(0);
                    let cg = rd_u16(raw, p + 2).unwrap_or(0);
                    out.push((p + 2, cg));
                    p += 4;
                    p += if flags & ARG_WORDS != 0 { 4 } else { 2 };
                    if flags & SCALE != 0 {
                        p += 2;
                    } else if flags & XY_SCALE != 0 {
                        p += 4;
                    } else if flags & TWO_BY_TWO != 0 {
                        p += 8;
                    }
                    if flags & MORE == 0 {
                        break;
                    }
                }
            }
        }
        out
    }

    fn table_bytes(&self, tag: &[u8; 4]) -> Result<&[u8], String> {
        let (off, len) = self
            .tables
            .get(tag)
            .copied()
            .ok_or_else(|| format!("字体缺少 {} 表", String::from_utf8_lossy(tag).trim()))?;
        Ok(&self.data[off..off + len])
    }

    /// 按文本子集化字体（保留复合字形依赖）。
    pub fn subset(&self, text: &str) -> Result<SubsetFont, String> {
        let mut chars: Vec<char> = Vec::new();
        for ch in text.chars() {
            if !chars.contains(&ch) {
                chars.push(ch);
            }
        }
        let mut char_gid: HashMap<char, u16> = HashMap::new();
        let mut need: BTreeSet<u16> = BTreeSet::new();
        need.insert(0);
        for &ch in &chars {
            let gid = self.glyph_id(ch);
            char_gid.insert(ch, gid);
            if gid != 0 {
                need.insert(gid);
            }
        }
        let mut queue: Vec<u16> = need.iter().copied().collect();
        let mut qi = 0usize;
        while qi < queue.len() {
            let g = queue[qi];
            qi += 1;
            for (_, cg) in self.components(g) {
                if need.insert(cg) {
                    queue.push(cg);
                }
            }
        }
        let gids: Vec<u16> = need.into_iter().collect();
        let mut old_to_new: HashMap<u16, u16> = HashMap::new();
        for (i, g) in gids.iter().enumerate() {
            old_to_new.insert(*g, i as u16);
        }
        for v in char_gid.values_mut() {
            *v = if *v == 0 {
                0
            } else {
                old_to_new.get(v).copied().unwrap_or(0)
            };
        }
        let mut gid_char: HashMap<u16, char> = HashMap::new();
        for &ch in &chars {
            let g = self.glyph_id(ch);
            if g != 0 {
                gid_char.entry(g).or_insert(ch);
            }
        }
        let mut to_unicode: HashMap<u16, char> = HashMap::new();
        let mut widths: HashMap<u16, u16> = HashMap::new();
        for (i, g) in gids.iter().enumerate() {
            let ng = i as u16;
            widths.insert(ng, self.advance(*g));
            if let Some(c) = gid_char.get(g) {
                to_unicode.insert(ng, *c);
            }
        }
        // glyf 与 loca（统一用长格式表）
        let mut glyf: Vec<u8> = Vec::new();
        let mut loca: Vec<u8> = Vec::new();
        loca.extend_from_slice(&0u32.to_be_bytes());
        for g in &gids {
            let raw = self.glyph_raw(*g)?;
            let mut buf = raw.to_vec();
            if !buf.is_empty() {
                for (off, cg) in self.components(*g) {
                    let ng = old_to_new.get(&cg).copied().unwrap_or(0);
                    if off + 2 <= buf.len() {
                        buf[off..off + 2].copy_from_slice(&ng.to_be_bytes());
                    }
                }
                while buf.len() % 4 != 0 {
                    buf.push(0);
                }
            }
            glyf.extend_from_slice(&buf);
            loca.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
        }
        // hmtx
        let mut hmtx = Vec::with_capacity(gids.len() * 4);
        for g in &gids {
            hmtx.extend_from_slice(&self.advance(*g).to_be_bytes());
            hmtx.extend_from_slice(&self.lsb(*g).to_be_bytes());
        }
        // head / hhea / maxp
        let mut head = self.table_bytes(b"head")?.to_vec();
        if head.len() < 54 {
            return Err("head 表过短".to_owned());
        }
        head[8..12].copy_from_slice(&0u32.to_be_bytes());
        head[50..52].copy_from_slice(&1i16.to_be_bytes());
        let mut hhea = self.table_bytes(b"hhea")?.to_vec();
        if hhea.len() < 36 {
            return Err("hhea 表过短".to_owned());
        }
        hhea[34..36].copy_from_slice(&(gids.len() as u16).to_be_bytes());
        let mut maxp = self.table_bytes(b"maxp")?.to_vec();
        if maxp.len() < 6 {
            return Err("maxp 表过短".to_owned());
        }
        maxp[4..6].copy_from_slice(&(gids.len() as u16).to_be_bytes());
        let mut out_tables: Vec<([u8; 4], Vec<u8>)> = vec![
            (*b"glyf", glyf),
            (*b"head", head),
            (*b"hhea", hhea),
            (*b"hmtx", hmtx),
            (*b"loca", loca),
            (*b"maxp", maxp),
        ];
        for tag in [b"cvt ", b"fpgm", b"prep"] {
            if let Some((off, len)) = self.tables.get(tag) {
                out_tables.push((*tag, self.data[*off..*off + *len].to_vec()));
            }
        }
        out_tables.sort_by_key(|a| a.0);
        let data = build_sfnt(&out_tables);
        Ok(SubsetFont {
            data,
            widths,
            to_unicode,
            char_gid,
        })
    }
}

/// 选择 Unicode cmap 子表：format 12 优先，其次 format 4。
fn pick_cmap(data: &[u8], cmap_off: usize) -> Option<(usize, u16)> {
    let n = rd_u16(data, cmap_off + 2)? as usize;
    let mut best: Option<(usize, u16, u32)> = None;
    for i in 0..n {
        let rec = cmap_off + 4 + i * 8;
        let pid = rd_u16(data, rec)?;
        let eid = rd_u16(data, rec + 2)?;
        let rel = rd_u32(data, rec + 4)? as usize;
        let sub = cmap_off.checked_add(rel)?;
        let format = rd_u16(data, sub)?;
        if format != 4 && format != 12 {
            continue;
        }
        let score = match (pid, eid, format) {
            (3, 10, 12) => 6,
            (0, _, 12) => 5,
            (3, 1, 4) => 4,
            (0, _, 4) => 3,
            (_, _, 12) => 2,
            _ => 1,
        };
        if best.map(|b| score > b.2).unwrap_or(true) {
            best = Some((sub, format, score));
        }
    }
    best.map(|(s, f, _)| (s, f))
}

fn lookup4(data: &[u8], sub: usize, ch: char) -> u16 {
    let cp = ch as u32;
    if cp > 0xFFFF {
        return 0;
    }
    let c = cp as u16;
    let seg_x2 = match rd_u16(data, sub + 6) {
        Some(v) => v as usize,
        None => return 0,
    };
    let seg = seg_x2 / 2;
    let end_base = sub + 14;
    let start_base = end_base + seg_x2 + 2;
    let delta_base = start_base + seg_x2;
    let range_base = delta_base + seg_x2;
    for i in 0..seg {
        let end = match rd_u16(data, end_base + i * 2) {
            Some(v) => v,
            None => return 0,
        };
        if c > end {
            continue;
        }
        let start = rd_u16(data, start_base + i * 2).unwrap_or(0);
        if c < start {
            return 0;
        }
        let delta = rd_u16(data, delta_base + i * 2).unwrap_or(0);
        let range = rd_u16(data, range_base + i * 2).unwrap_or(0);
        if range == 0 {
            return c.wrapping_add(delta);
        }
        let addr = range_base + i * 2 + range as usize + 2 * (c - start) as usize;
        let g = match rd_u16(data, addr) {
            Some(v) => v,
            None => return 0,
        };
        if g == 0 {
            return 0;
        }
        return g.wrapping_add(delta);
    }
    0
}

fn lookup12(data: &[u8], sub: usize, cp: u32) -> Option<u32> {
    let groups = rd_u32(data, sub + 12)? as usize;
    let base = sub + 16;
    let mut lo = 0usize;
    let mut hi = groups;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let g = base + mid * 12;
        let start = rd_u32(data, g)?;
        let end = rd_u32(data, g + 4)?;
        if cp < start {
            hi = mid;
        } else if cp > end {
            lo = mid + 1;
        } else {
            let sg = rd_u32(data, g + 8)?;
            return Some(sg + (cp - start));
        }
    }
    None
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut i = 0usize;
    while i < data.len() {
        let mut chunk = [0u8; 4];
        let mut j = 0usize;
        while j < 4 {
            if i + j < data.len() {
                chunk[j] = data[i + j];
            }
            j += 1;
        }
        sum = sum.wrapping_add(u32::from_be_bytes(chunk));
        i += 4;
    }
    sum
}

fn build_sfnt(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let n = tables.len();
    let entry_selector = (usize::BITS - 1 - n.leading_zeros()) as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = (n as u16) * 16 - search_range;
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());
    let base = 12 + 16 * n;
    let mut body = Vec::new();
    let mut head_off: Option<usize> = None;
    for (tag, data) in tables {
        let off = base + body.len();
        if tag == b"head" {
            head_off = Some(off);
        }
        out.extend_from_slice(tag);
        out.extend_from_slice(&table_checksum(data).to_be_bytes());
        out.extend_from_slice(&(off as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    out.extend_from_slice(&body);
    if let Some(ho) = head_off {
        if ho + 12 <= out.len() {
            let total = table_checksum(&out);
            let adj = 0xB1B0_AFBAu32.wrapping_sub(total);
            out[ho + 8..ho + 12].copy_from_slice(&adj.to_be_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system_font() -> Option<Vec<u8>> {
        let windir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("C:/Windows"));
        for name in [
            "simhei.ttf",
            "simkai.ttf",
            "simfang.ttf",
            "Deng.ttf",
            "arial.ttf",
        ] {
            let path = windir.join("Fonts").join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                if FontFace::parse(bytes.clone()).is_ok() {
                    return Some(bytes);
                }
            }
        }
        None
    }

    #[test]
    fn 解析系统字体并查到字形度量() {
        let Some(bytes) = system_font() else {
            return;
        };
        let font = FontFace::parse(bytes).unwrap();
        assert!(font.units_per_em > 0);
        assert!(font.num_glyphs() > 100);
        let g = font.glyph_id('中');
        if g != 0 {
            assert!(font.advance(g) > 0);
        }
    }

    #[test]
    fn 子集字体结构完整且显著变小() {
        let Some(bytes) = system_font() else {
            return;
        };
        let orig_len = bytes.len();
        let font = FontFace::parse(bytes).unwrap();
        let sub = font.subset("内部资料 2026").unwrap();
        assert!(
            sub.data.len() < orig_len / 4,
            "subset {} vs {}",
            sub.data.len(),
            orig_len
        );
        assert_eq!(&sub.data[..4], &0x0001_0000u32.to_be_bytes());
        let n = rd_u16(&sub.data, 4).unwrap() as usize;
        let mut tags: Vec<String> = Vec::new();
        for i in 0..n {
            let rec = 12 + i * 16;
            tags.push(String::from_utf8_lossy(&sub.data[rec..rec + 4]).to_string());
        }
        for t in ["glyf", "head", "hhea", "hmtx", "loca", "maxp"] {
            assert!(tags.iter().any(|x| x == t), "missing table {t}");
        }
        let ng = sub.char_gid.get(&'内').copied().unwrap_or(0);
        if ng != 0 {
            assert!(sub.widths.contains_key(&ng));
            assert_eq!(sub.to_unicode.get(&ng), Some(&'内'));
        }
    }
}
