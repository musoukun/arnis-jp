use serde::Serialize;
use std::path::Path;

/// Mapping between geographic and Minecraft world coordinates.
/// Generated alongside the world for use by external post-processing tools.
#[derive(Debug, Serialize)]
pub struct WorldMapping {
    /// The geographic bounding box used for generation [min_lat, min_lng, max_lat, max_lng]
    pub bbox: [f64; 4],
    /// Scale factor (blocks per meter)
    pub scale: f64,
    /// Computed scale factor for X axis (longitude → X)
    pub scale_factor_x: f64,
    /// Computed scale factor for Z axis (latitude → Z)
    pub scale_factor_z: f64,
    /// Ground Y level in the Minecraft world
    pub ground_level: i32,
    /// Min latitude of bbox (for reverse mapping)
    pub min_lat: f64,
    /// Min longitude of bbox (for reverse mapping)
    pub min_lng: f64,
    /// Latitude span
    pub len_lat: f64,
    /// Longitude span
    pub len_lng: f64,
}

impl WorldMapping {
    /// Save the mapping as world_mapping.json.
    pub fn save_to_json(&self, output_dir: &Path) -> Result<(), String> {
        let json_path = output_dir.join("world_mapping.json");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize world mapping: {e}"))?;
        std::fs::write(&json_path, json)
            .map_err(|e| format!("Failed to write world_mapping.json: {e}"))?;

        println!("Saved world mapping to {}", json_path.display());

        Ok(())
    }
}
