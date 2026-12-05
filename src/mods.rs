#[derive(Debug, Clone)]
pub struct Mod {
    pub name: &'static str,
    pub main_script: Option<&'static str>,
}

pub const PHOTONICAL: Mod = Mod {
    name: "Photonical",
    main_script: Some("./scripts/main.lua"),
};
