//! Makes `data/minimaps.gray`: every look of the ARAM map and of the Rift as a grey picture of 64 x 64, one below the other, for `hud::find_map`.
//! Needed again only when Riot adds a look. Put the 512 x 512 minimaps from CommunityDragon in a folder under the names below
//! (`game/assets/maps/info/map12` and `map11`), and run it from `src-tauri`: `cargo run --example minimaps -- <folder>`.
#[cfg(windows)]
fn main() {
    let folder = std::env::args().nth(1).expect("the folder with the pictures");
    let mut out = vec![];
    // The order matters: `BLOOM` in `hud.rs` is the third, and from `RIFT` on it is the Rift. What Baron's pit looks like makes no difference.
    for name in ["2dlevelminimap", "2dlevelminimap_bilgewater2", "2dlevelminimap_bloom", "2dlevelminimap_crepe", "jademinimap",
        "2dlevelminimap_base_baron1", "2dlevelminimap_infernal_baron1", "2dlevelminimap_mountain_baron1", "2dlevelminimap_ocean_baron1", "2dlevelminimap_cloud_baron1", "2dlevelminimap_hextech_baron1"] {
        let s = peel_lib::vision::decode(&std::fs::read(format!("{folder}/{name}.png")).expect(name)).expect(name);
        let n = s.w / 64;
        for y in 0..64 { for x in 0..64 {
            let sum: usize = (0..n * n).map(|i| { let p = ((y * n + i / n) * s.w + x * n + i % n) * 4; s.px[p..p + 3].iter().map(|v| *v as usize * s.px[p + 3] as usize / 255).sum::<usize>() }).sum(); // the Rift's walls are see-through, and League has black behind them
            out.push((sum as f64 / (3 * n * n) as f64).round() as u8);
        } }
    }
    std::fs::write("data/minimaps.gray", &out).unwrap();
    println!("{} looks", out.len() / 64 / 64);
}
#[cfg(not(windows))]
fn main() {}
