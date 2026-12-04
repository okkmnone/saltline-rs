//! Data-driven weapon behavior and tuning; one spec per gameplay archetype.

#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeaponKind {
    Smg = 0,
    Rifle = 1,
    Shotgun = 2,
    Dmr = 3,
    Sniper = 4,
}

impl WeaponKind {
    pub const ALL: [Self; 5] = [
        Self::Smg,
        Self::Rifle,
        Self::Shotgun,
        Self::Dmr,
        Self::Sniper,
    ];
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn from_slot(slot: usize) -> Option<Self> {
        match slot {
            0 => Some(Self::Smg),
            1 => Some(Self::Rifle),
            2 => Some(Self::Shotgun),
            3 => Some(Self::Dmr),
            4 => Some(Self::Sniper),
            _ => None,
        }
    }
}

/// Weapon class configuration independent of input, renderer and weapon meshes.
#[derive(Debug, Clone, Copy)]
pub struct WeaponSpec {
    pub kind: WeaponKind,
    pub name_key: &'static str,
    pub class_key: &'static str,
    pub magazine: u32,
    pub reserve: u32,
    pub rpm: f32,
    pub damage: f32,
    pub pellets: u8,
    pub spread: f32,
    pub reload_seconds: f32,
    pub automatic: bool,
    pub recoil: f32,
    pub range: f32,
}

pub const WEAPON_SPECS: [WeaponSpec; 5] = [
    WeaponSpec {
        kind: WeaponKind::Smg,
        name_key: "weapon.pac9",
        class_key: "weapon.class_smg",
        magazine: 30,
        reserve: 150,
        rpm: 720.0,
        damage: 26.0,
        pellets: 1,
        spread: 0.013,
        reload_seconds: 2.1,
        automatic: true,
        recoil: 0.009,
        range: 160.0,
    },
    WeaponSpec {
        kind: WeaponKind::Rifle,
        name_key: "weapon.rifle",
        class_key: "weapon.class_rifle",
        magazine: 30,
        reserve: 180,
        rpm: 650.0,
        damage: 34.0,
        pellets: 1,
        spread: 0.008,
        reload_seconds: 2.55,
        automatic: true,
        recoil: 0.016,
        range: 230.0,
    },
    WeaponSpec {
        kind: WeaponKind::Shotgun,
        name_key: "weapon.shotgun",
        class_key: "weapon.class_shotgun",
        magazine: 8,
        reserve: 48,
        rpm: 72.0,
        damage: 12.0,
        pellets: 9,
        spread: 0.072,
        reload_seconds: 3.1,
        automatic: false,
        recoil: 0.055,
        range: 75.0,
    },
    WeaponSpec {
        kind: WeaponKind::Dmr,
        name_key: "weapon.dmr",
        class_key: "weapon.class_dmr",
        magazine: 20,
        reserve: 100,
        rpm: 330.0,
        damage: 62.0,
        pellets: 1,
        spread: 0.0035,
        reload_seconds: 2.8,
        automatic: false,
        recoil: 0.023,
        range: 310.0,
    },
    WeaponSpec {
        kind: WeaponKind::Sniper,
        name_key: "weapon.sniper",
        class_key: "weapon.class_sniper",
        magazine: 5,
        reserve: 35,
        rpm: 48.0,
        damage: 140.0,
        pellets: 1,
        spread: 0.001,
        reload_seconds: 3.5,
        automatic: false,
        recoil: 0.065,
        range: 450.0,
    },
];

impl WeaponSpec {
    pub fn for_kind(kind: WeaponKind) -> &'static Self {
        &WEAPON_SPECS[kind.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn five_distinct_class_profiles_with_valid_parameters() {
        assert!(WEAPON_SPECS.len() < 10);
        for (index, spec) in WEAPON_SPECS.iter().enumerate() {
            assert_eq!(index, spec.kind.index());
            assert!(spec.damage > 0.0 && spec.magazine > 0 && spec.rpm > 0.0);
            assert!(spec.pellets > 0 && spec.range > 0.0);
        }
        assert_eq!(WeaponSpec::for_kind(WeaponKind::Smg).rpm, 720.0);
    }
}
