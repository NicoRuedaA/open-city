/// Which packed word stores a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Domain {
    /// Permanent traits: never changed by age or presentation.
    Identity,
    /// Styling and acquired marks.
    Appearance,
}

pub(crate) struct Spec {
    pub key: &'static str,
    pub domain: Domain,
    pub offset: u32,
    pub length: u32,
    pub assets: &'static [&'static str],
    /// Number of values in codes older than SF3; later assets are only for
    /// faces with a [`crate::Variation`].
    pub classic: u32,
}

macro_rules! features {
    ($($name:ident $key:literal $domain:ident $offset:literal $length:literal $classic:literal [$($asset:literal),+ $(,)?])+) => {
        /// An editable facial feature. Values index into [`Feature::assets`].
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Feature { $($name),+ }

        impl Feature {
            /// Every feature, identity first, in the original catalog order.
            pub const ALL: &'static [Feature] = &[$(Feature::$name),+];

            pub(crate) const fn spec(self) -> &'static Spec {
                match self {
                    $(Feature::$name => &Spec {
                        key: $key,
                        domain: Domain::$domain,
                        offset: $offset,
                        length: $length,
                        assets: &[$($asset),+],
                        classic: $classic,
                    }),+
                }
            }
        }
    };
}

// Offsets, lengths and catalog order are a frozen format: saved codes depend on them.
features! {
    Head "head" Identity 0 3 6 ["head/oval", "head/broad", "head/long", "head/square", "head/round", "head/tapered"]
    Skin "skin" Identity 3 3 8 ["skin/01", "skin/02", "skin/03", "skin/04", "skin/05", "skin/06", "skin/07", "skin/08"]
    Eyes "eyes" Identity 6 3 6 ["eyes/almond", "eyes/round", "eyes/deep", "eyes/narrow", "eyes/upturned", "eyes/downturned"]
    Brows "brows" Identity 9 3 8 ["brows/soft", "brows/flat", "brows/arched", "brows/thick", "brows/short", "brows/angular", "brows/low", "brows/high"]
    Nose "nose" Identity 12 3 8 ["nose/straight", "nose/wide", "nose/narrow", "nose/short", "nose/long", "nose/aquiline", "nose/rounded", "nose/flat-bridge"]
    Mouth "mouth" Identity 15 3 7 ["mouth/neutral", "mouth/wide", "mouth/narrow", "mouth/full", "mouth/thin", "mouth/upturned", "mouth/downturned"]
    Freckles "freckles" Identity 18 1 2 ["freckles/off", "freckles/on"]
    EyeColor "eyeColor" Identity 19 2 4 ["eye/brown", "eye/hazel", "eye/blue", "eye/green"]
    EarShape "earShape" Identity 21 2 4 ["ears/average", "ears/small", "ears/large", "ears/projecting"]
    Jaw "jaw" Identity 23 3 6 ["jaw/very-narrow", "jaw/narrow", "jaw/average", "jaw/broad", "jaw/very-broad", "jaw/angular"]
    FaceProportion "faceProportion" Identity 26 3 6 ["ratio/compact", "ratio/short", "ratio/average", "ratio/long", "ratio/very-long", "ratio/high-forehead"]
    Hair "hair" Appearance 0 4 12 ["hair/short-01", "hair/short-02", "hair/short-03", "hair/short-04", "hair/medium-01", "hair/medium-02", "hair/curly-01", "hair/long-01", "hair/long-02", "hair/fade-01", "hair/braids-01", "hair/bun-01", "hair/afro-01", "hair/slick-01", "hair/mullet-01", "hair/waves-01"]
    Beard "beard" Appearance 4 3 6 ["beard/none", "beard/stubble", "beard/short", "beard/full", "beard/goatee", "beard/moustache", "beard/long", "beard/chin-strap"]
    HairColor "hairColor" Appearance 7 3 8 ["hair/black", "hair/dark-brown", "hair/brown", "hair/light-brown", "hair/blond", "hair/golden", "hair/auburn", "hair/grey"]
    HairVisible "hairVisible" Appearance 10 1 2 ["hair/hidden", "hair/visible"]
    Glasses "glasses" Appearance 11 1 2 ["glasses/off", "glasses/on"]
    Scar "scar" Appearance 12 1 2 ["scar/off", "scar/on"]
    Headwear "headwear" Appearance 13 3 1 ["headwear/none", "headwear/cap", "headwear/cap-backwards", "headwear/beanie", "headwear/bucket-hat", "headwear/trilby", "headwear/helmet"]
}

impl Feature {
    /// Stable textual key, as used by the original project.
    pub const fn key(self) -> &'static str {
        self.spec().key
    }

    /// Stable logical asset ids, one per value. Not every face can use all of
    /// them: see [`crate::Profile::choices`].
    pub const fn assets(self) -> &'static [&'static str] {
        self.spec().assets
    }

    /// Number of values in codes older than SF3.
    pub(crate) const fn classic_count(self) -> u32 {
        self.spec().classic
    }

    pub(crate) const fn mask(self) -> u32 {
        (1 << self.spec().length) - 1
    }

    pub(crate) const fn read(self, word: u32) -> u32 {
        (word >> self.spec().offset) & self.mask()
    }

    /// Store `value`, clamped to the last classic one.
    pub(crate) fn write(self, word: u32, value: u32) -> u32 {
        self.store(word, value.min(self.classic_count() - 1))
    }

    /// Store a value that is known to be valid.
    pub(crate) fn store(self, word: u32, value: u32) -> u32 {
        let offset = self.spec().offset;
        (word & !(self.mask() << offset)) | (value << offset)
    }
}
