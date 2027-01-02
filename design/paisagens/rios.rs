//! Evolução do relevo: o chão sobe e os rios cavam (Braun e Willett, 2013).
//! rios ENTRADA SAIDA n passos k difusao talude
//! ENTRADA: f32 em sequência: altura inicial, soerguimento, água (1 = nível fixo).
use std::{cmp::Ordering, collections::BinaryHeap, env, fs};
#[derive(PartialEq)]
struct No(f32, usize);
impl Eq for No {}
impl Ord for No { fn cmp(&self, o: &Self) -> Ordering { o.0.total_cmp(&self.0) } }
impl PartialOrd for No { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
fn main() {
    let a: Vec<String> = env::args().collect();
    let v: Vec<f32> = fs::read(&a[1]).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    let n: usize = a[3].parse().unwrap();
    let (passos, k, dif, tal): (usize, f32, f32, f32) = (a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap(), a[7].parse().unwrap());
    let m = n * n;
    let (mut h, u, agua) = (v[..m].to_vec(), &v[m..2 * m], &v[2 * m..3 * m]);
    let cel = 26. / n as f32;
    let viz: [(i32, i32, f32); 8] = [(1,0,1.),(-1,0,1.),(0,1,1.),(0,-1,1.),(1,1,1.4142),(-1,1,1.4142),(1,-1,1.4142),(-1,-1,1.4142)];
    let fixo = |i: usize| { let (x, y) = (i % n, i / n); agua[i] > 0.5 || x == 0 || y == 0 || x == n - 1 || y == n - 1 };
    let (mut area, mut rec, mut dist) = (vec![0f32; m], vec![0usize; m], vec![1f32; m]);
    let mut seed = 88172645463325252u64;
    for p in 0..passos {
        // Inundação por prioridade: todo ponto acha um caminho até a água, sem buracos.
        let mut ordem = Vec::with_capacity(m);
        let mut visto = vec![false; m];
        let mut fila = BinaryHeap::new();
        let mut cheio = h.clone();
        for i in 0..m { if fixo(i) { visto[i] = true; rec[i] = i; fila.push(No(h[i], i)); } }
        while let Some(No(z, i)) = fila.pop() {
            ordem.push(i);
            let (x, y) = ((i % n) as i32, (i / n) as i32);
            for &(dx, dy, _) in &viz {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= n as i32 || b >= n as i32 { continue; }
                let j = b as usize * n + a as usize;
                if visto[j] { continue; }
                visto[j] = true; cheio[j] = h[j].max(z + 1e-6); rec[j] = i;
                fila.push(No(cheio[j], j));
            }
        }
        // Desce pela encosta mais íngreme, com um pouco de acaso para os rios não andarem em grade.
        for i in 0..m {
            if fixo(i) { continue; }
            let (x, y) = ((i % n) as i32, (i / n) as i32);
            let mut melhor = 0.;
            for &(dx, dy, d) in &viz {
                let j = (y + dy) as usize * n + (x + dx) as usize;
                seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                let s = (cheio[i] - cheio[j]) / d * (0.75 + 0.5 * (seed % 1000) as f32 / 1000.);
                if s > melhor { melhor = s; rec[i] = j; dist[i] = d * cel; }
            }
        }
        ordem.sort_unstable_by(|&a, &b| cheio[a].total_cmp(&cheio[b]));
        area.fill(cel * cel);
        for &i in ordem.iter().rev() { if rec[i] != i { let q = area[i]; area[rec[i]] += q; } }
        for &i in &ordem {
            if fixo(i) { continue; }
            let f = k * area[i].powf(0.46) / dist[i];
            let baixo = h[rec[i]];
            let novo = (h[i] + u[i] + f * baixo) / (1. + f);
            h[i] = novo.min(baixo + tal * dist[i]).max(baixo.min(h[i]));
        }
        if dif > 0. {
            let g = h.clone();
            for y in 1..n - 1 { for x in 1..n - 1 { let i = y * n + x; if agua[i] < 0.5 {
                h[i] += dif * (g[i - 1] + g[i + 1] + g[i - n] + g[i + n] - 4. * g[i]);
            } } }
        }
        if p + 1 == passos { println!("{} max {:.2}", a[2], h.iter().cloned().fold(0., f32::max)); }
    }
    let mut out = Vec::with_capacity(m * 8);
    for x in h.iter().chain(&area) { out.extend(x.to_le_bytes()); }
    fs::write(&a[2], out).unwrap();
}
