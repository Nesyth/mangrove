use crate::*;
use std::collections::BTreeMap;
const SAMPLES: usize = 8;

pub(crate) fn record_calls(g: &Game, seconds: u64, tag: &str) -> Result<String, String> {
    let mut agg: BTreeMap<(u32, u32), (usize, u8, Vec<String>)> = BTreeMap::new();
    let mut kept = 0usize;
    let total = hook::watch_each(g, seconds, |c| {
        kept += 1;
        let e = agg.entry((c.script, c.rva)).or_insert((0, c.argc, Vec::new()));
        e.0 += 1;
        if e.2.len() < SAMPLES {
            let s =
                c.args[..usize::from(c.argc).min(14)].iter().map(|a| format!("{a:x}")).collect::<Vec<_>>().join(" ");
            if !e.2.contains(&s) {
                e.2.push(s);
            }
        }
    })
    .ok_or("THE HOOK IS NOT READY, TRY AGAIN IN A FEW SECONDS")?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let name = format!("watch-{tag}-{secs}.tsv");
    let mut out = format!("# {tag} {seconds}s {total} calls {kept} read\n");
    for ((script, rva), (n, argc, samples)) in &agg {
        out.push_str(&format!(
            "{script}\t0x{:x}\t{argc}\t{n}\t{}\n",
            0x1_4000_0000u64 + u64::from(*rva),
            samples.join(" | ")
        ));
    }
    std::fs::write(data_dir().join(&name), out).map_err(|e| e.to_string())?;
    let scripts: std::collections::BTreeSet<u32> = agg.keys().map(|k| k.0).collect();
    Ok(format!("RECORDED {} NATIVES FROM {} SCRIPTS TO {name}", agg.len(), scripts.len()))
}

pub(crate) fn thread_calls(g: &Game, seconds: u64) -> Result<String, String> {
    let plain = hook::PLAIN_NATIVE as u32;
    let coords = 0x3c1_36d0u32;
    let mut by: BTreeMap<u32, (u64, u64, u64, std::collections::BTreeSet<u32>)> = BTreeMap::new();
    let total = hook::watch_each(g, seconds, |c| {
        let e = by.entry(c.thread).or_default();
        e.0 += 1;
        if c.rva == plain {
            e.1 += 1;
        }
        if c.rva == coords {
            e.2 += 1;
        }
        e.3.insert(c.script);
    })
    .ok_or("THE HOOK IS NOT READY, TRY AGAIN IN A FEW SECONDS")?;
    let mut rows: Vec<_> = by.into_iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.1 .0));
    let mut out = format!("{total} calls, owner script {}", hook::owner(g));
    for (t, (n, p, s, scripts)) in rows {
        let list: Vec<String> = scripts.iter().take(12).map(u32::to_string).collect();
        out.push_str(&format!(
            " ; thread {t}: {n} calls, {p} plain, {s} set-coords, {} scripts [{}]",
            scripts.len(),
            list.join(",")
        ));
    }
    Ok(out)
}

pub(crate) fn script_list(g: &Game, raw: bool) -> String {
    let rva = game::SCRIPT_REGISTRY_RVA;
    let cap = g.u32_at(g.base + rva).unwrap_or(0).min(8192) as u64;
    let tab = g.u64_at(g.base + rva + 8).unwrap_or(0);
    let mut rows = Vec::new();
    for i in 0..cap {
        let id = g.u32_at(tab + i * 16).unwrap_or(0);
        let obj = g.u64_at(tab + i * 16 + 8).unwrap_or(0);
        if id == 0 || obj == 0 {
            continue;
        }
        let state = g.read::<1>(obj + 0x344).map_or(255, |b| b[0]);
        let mut row = format!("{id}:{state}");
        if raw {
            if let Some(b) = g.read::<0x60>(obj) {
                let words: Vec<String> =
                    b.chunks(4).map(|c| format!("{:08x}", u32::from_le_bytes(c.try_into().unwrap()))).collect();
                row.push_str(&format!(" [{}]", words.join(" ")));
            }
        }
        rows.push(row);
    }
    format!("{} scripts: {}", rows.len(), rows.join(" ; "))
}
