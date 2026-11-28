//! Offline "near which town" lookup over GeoNames cities15000 (CC BY 4.0, see data/NOTICE).

use std::io::Read;
use std::sync::OnceLock;

struct Place {
    label: String,
    lat: f64,
    lon: f64,
    population: u64,
}

static DATA: &[u8] = include_bytes!("../data/places.tsv.gz");
static PLACES: OnceLock<Vec<Place>> = OnceLock::new();

fn places() -> &'static [Place] {
    PLACES.get_or_init(|| {
        let mut s = String::new();
        flate2::read::GzDecoder::new(DATA).read_to_string(&mut s).expect("bundled place list is valid gzip");
        s.lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                let (name, cc, lat, lon, pop) = (c.next()?, c.next()?, c.next()?, c.next()?, c.next()?);
                Some(Place {
                    label: format!("{name}, {cc}"),
                    lat: lat.parse().ok()?,
                    lon: lon.parse().ok()?,
                    population: pop.parse().unwrap_or(0),
                })
            })
            .collect()
    })
}

fn km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let a = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * ((lon2 - lon1).to_radians() / 2.0).sin().powi(2);
    6371.0 * 2.0 * a.sqrt().asin()
}

/// The best-known place near a point: the most populous within 25 km (so a city, not one of its
/// districts), else the nearest within 50 km, else `None`.
pub fn nearest_place(lat: f64, lon: f64) -> Option<String> {
    if !(lat.is_finite() && lon.is_finite()) {
        return None;
    }
    let near: Vec<(f64, &Place)> =
        places().iter().map(|p| (km(lat, lon, p.lat, p.lon), p)).filter(|(d, _)| *d <= 50.0).collect();
    near.iter()
        .filter(|(d, _)| *d <= 25.0)
        .max_by_key(|(_, p)| p.population)
        .or_else(|| near.iter().min_by(|a, b| a.0.total_cmp(&b.0)))
        .map(|(_, p)| p.label.clone())
}
