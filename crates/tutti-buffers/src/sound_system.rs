//! [`SoundSystem`], the standard speaker setups and where their loudspeakers stand.

use crate::{ChannelCount, MAX_CHANNELS, Speaker, SpeakerArrangement};
use Speaker::{
    BackLeft, BackRight, FrontCenter, FrontLeft, FrontRight, LowFrequency, SideLeft, SideRight,
    TopBackLeft, TopBackRight, TopFrontLeft, TopFrontRight,
};
use tutti_units::{Azimuth, Direction, Elevation};

/// A standard speaker setup, such as stereo, 5.1 or 7.1.4.
///
/// Each has a fixed channel order. The numbers count the speakers around you, the subwoofers and
/// the speakers overhead.
///
/// # Examples
///
/// ```
/// use tutti_buffers::{SoundSystem, Speaker};
///
/// assert_eq!(SoundSystem::Surround51.channels().count(), 6);
/// assert_eq!(SoundSystem::Surround51.label(Speaker::SideLeft), Some("M+110"));
/// assert_eq!(SoundSystem::Surround71.label(Speaker::SideLeft), Some("M+090"));
/// ```
///
/// # Where the speakers stand
///
/// The same [`Speaker`] can stand at a different angle in different setups. `SideLeft` is at 110
/// degrees in 5.1 and at 90 in 7.1. So ask the setup, with [`direction`](Self::direction) or
/// [`label`](Self::label).
///
/// # Background
///
/// The name and the angles come from ITU-R BS.2051-3, which calls its loudspeaker setups *sound
/// systems* (Table 1), written `upper+middle+bottom` as in 4+7+0. A setup is also called a *bed*.
///
/// A label such as `M+110` gives the layer, then the angle, positive to the left. `M` is ear
/// height, `U` is 30 degrees up and `B` is 30 degrees down. The room tolerances of its Tables 3 to
/// 12 are not represented.
///
/// | `SoundSystem` | BS.2051 |
/// |---|---|
/// | `Stereo` | system A (0+2+0) |
/// | `Surround50`, `Surround51` | system B (0+5+0) |
/// | `Surround512` | system C (2+5+0) |
/// | `Surround514` | system D (4+5+0) |
/// | `Surround70`, `Surround71` | system I (0+7+0) |
/// | `Surround714` | system J (4+7+0) |
/// | `Mono`, `Quad`, `Surround712` | none: this crate's convention |
///
/// 5.0 and 7.0 are 5.1 and 7.1 without the subwoofer. For the last row, mono is at 0 degrees and
/// quad at 45 and 135 degrees each side. 7.1.2 is system J without its top back pair (U±135), so it
/// keeps the top front pair (U±045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SoundSystem {
    /// One channel at the front centre.
    Mono,
    /// `FL FR`.
    Stereo,
    /// `FL FR BL BR`.
    Quad,
    /// 5.0: `FL FR FC SL SR`.
    Surround50,
    /// 5.1: `FL FR FC LFE SL SR`.
    Surround51,
    /// 7.0: `FL FR FC SL SR BL BR`.
    Surround70,
    /// 7.1: `FL FR FC LFE SL SR BL BR`.
    Surround71,
    /// 5.1.2: 5.1 then `TFL TFR`.
    Surround512,
    /// 5.1.4: 5.1 then `TFL TFR TBL TBR`.
    Surround514,
    /// 7.1.2: 7.1 then `TFL TFR`.
    Surround712,
    /// 7.1.4: 7.1 then `TFL TFR TBL TBR`.
    Surround714,
}

/// One row of the position table: a speaker of a bed and where BS.2051 puts it.
#[derive(Debug, Clone, Copy)]
struct Row {
    speaker: Speaker,
    /// The BS.2051 loudspeaker label, `M+110`; the LFE's is `LFE1`.
    label: &'static str,
    /// The nominal direction, `None` for the LFE.
    direction: Option<Direction>,
}

/// A row at the azimuth and elevation, in degrees, BS.2051 Table 1 gives it.
const fn at(speaker: Speaker, label: &'static str, azimuth: f64, elevation: f64) -> Row {
    Row {
        speaker,
        label,
        direction: Some(Direction::new(
            Azimuth::new(azimuth),
            Elevation::new(elevation).unwrap(),
        )),
    }
}

const C: Row = at(FrontCenter, "M+000", 0.0, 0.0);
const LFE: Row = Row {
    speaker: LowFrequency,
    label: "LFE1",
    direction: None,
};
const L30: Row = at(FrontLeft, "M+030", 30.0, 0.0);
const R30: Row = at(FrontRight, "M-030", -30.0, 0.0);
const L45: Row = at(FrontLeft, "M+045", 45.0, 0.0);
const R45: Row = at(FrontRight, "M-045", -45.0, 0.0);
const SL110: Row = at(SideLeft, "M+110", 110.0, 0.0);
const SR110: Row = at(SideRight, "M-110", -110.0, 0.0);
const SL90: Row = at(SideLeft, "M+090", 90.0, 0.0);
const SR90: Row = at(SideRight, "M-090", -90.0, 0.0);
const BL135: Row = at(BackLeft, "M+135", 135.0, 0.0);
const BR135: Row = at(BackRight, "M-135", -135.0, 0.0);
const TFL30: Row = at(TopFrontLeft, "U+030", 30.0, 30.0);
const TFR30: Row = at(TopFrontRight, "U-030", -30.0, 30.0);
const TFL45: Row = at(TopFrontLeft, "U+045", 45.0, 30.0);
const TFR45: Row = at(TopFrontRight, "U-045", -45.0, 30.0);
const TBL110: Row = at(TopBackLeft, "U+110", 110.0, 30.0);
const TBR110: Row = at(TopBackRight, "U-110", -110.0, 30.0);
const TBL135: Row = at(TopBackLeft, "U+135", 135.0, 30.0);
const TBR135: Row = at(TopBackRight, "U-135", -135.0, 30.0);

/// Quad's rows take the 45 and 135 degree convention, as no BS.2051 system
/// states a quad.
const QUAD: [Row; 4] = [L45, R45, BL135, BR135];
const MONO: [Row; 1] = [C];
const STEREO: [Row; 2] = [L30, R30];
const S50: [Row; 5] = [L30, R30, C, SL110, SR110];
const S51: [Row; 6] = [L30, R30, C, LFE, SL110, SR110];
const S70: [Row; 7] = [L30, R30, C, SL90, SR90, BL135, BR135];
const S71: [Row; 8] = [L30, R30, C, LFE, SL90, SR90, BL135, BR135];
const S512: [Row; 8] = [L30, R30, C, LFE, SL110, SR110, TFL30, TFR30];
const S514: [Row; 10] = [L30, R30, C, LFE, SL110, SR110, TFL30, TFR30, TBL110, TBR110];
const S712: [Row; 10] = [L30, R30, C, LFE, SL90, SR90, BL135, BR135, TFL45, TFR45];
const S714: [Row; 12] = [
    L30, R30, C, LFE, SL90, SR90, BL135, BR135, TFL45, TFR45, TBL135, TBR135,
];

impl SoundSystem {
    /// Every setup, from the fewest channels to the most.
    pub const ALL: [SoundSystem; 11] = [
        Self::Mono,
        Self::Stereo,
        Self::Quad,
        Self::Surround50,
        Self::Surround51,
        Self::Surround70,
        Self::Surround71,
        Self::Surround512,
        Self::Surround514,
        Self::Surround712,
        Self::Surround714,
    ];

    fn rows(self) -> &'static [Row] {
        match self {
            Self::Mono => &MONO,
            Self::Stereo => &STEREO,
            Self::Quad => &QUAD,
            Self::Surround50 => &S50,
            Self::Surround51 => &S51,
            Self::Surround70 => &S70,
            Self::Surround71 => &S71,
            Self::Surround512 => &S512,
            Self::Surround514 => &S514,
            Self::Surround712 => &S712,
            Self::Surround714 => &S714,
        }
    }

    fn row(self, speaker: Speaker) -> Option<&'static Row> {
        self.rows().iter().find(|r| r.speaker == speaker)
    }

    /// Returns the speakers in channel order.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{SoundSystem, Speaker::*};
    ///
    /// assert_eq!(
    ///     SoundSystem::Surround51.arrangement().as_slice(),
    ///     [FrontLeft, FrontRight, FrontCenter, LowFrequency, SideLeft, SideRight]
    /// );
    /// ```
    #[must_use]
    pub fn arrangement(self) -> SpeakerArrangement {
        let speakers = self.rows().iter().map(|r| r.speaker);
        // The table names no speaker twice and the widest system is twelve channels, inside
        // `MAX_CHANNELS` (both pinned by a test), so no list is refused.
        match SpeakerArrangement::from_format(speakers) {
            Some(arrangement) => arrangement,
            None => unreachable!("a sound system fits an arrangement"),
        }
    }

    /// Returns the number of channels.
    ///
    /// # Examples
    ///
    /// 5.1 has five speakers and a subwoofer:
    ///
    /// ```
    /// use tutti_buffers::{ChannelCount, SoundSystem};
    ///
    /// assert_eq!(SoundSystem::Surround51.channels(), ChannelCount::from(6));
    /// ```
    #[must_use]
    pub fn channels(self) -> ChannelCount {
        ChannelCount::clamped(self.rows().len())
    }

    /// Returns the direction of `speaker` as seen from the listener.
    ///
    /// Returns `None` for the subwoofer channel, which has no position, and for a speaker that the
    /// setup lacks. [`Quad`](Self::Quad) has `BackLeft`, not `SideLeft`.
    ///
    /// # Examples
    ///
    /// ```
    /// use tutti_buffers::{SoundSystem, Speaker};
    ///
    /// assert!(SoundSystem::Stereo.direction(Speaker::FrontLeft).is_some());
    /// assert_eq!(SoundSystem::Surround71.direction(Speaker::LowFrequency), None);
    /// assert_eq!(SoundSystem::Quad.direction(Speaker::SideLeft), None);
    /// ```
    #[must_use]
    pub fn direction(self, speaker: Speaker) -> Option<Direction> {
        self.row(speaker)?.direction
    }

    /// Returns the BS.2051 label of `speaker`, such as `M+110`, or `None` if the setup lacks it.
    ///
    /// The subwoofer channel is `LFE1`. [`Mono`](Self::Mono), [`Quad`](Self::Quad) and
    /// [`Surround712`](Self::Surround712) are not in BS.2051; their labels give this crate's
    /// angles.
    ///
    /// # Examples
    ///
    /// The left surround of 5.1 is at 110 degrees to the left:
    ///
    /// ```
    /// use tutti_buffers::{SoundSystem, Speaker};
    ///
    /// assert_eq!(SoundSystem::Surround51.label(Speaker::SideLeft), Some("M+110"));
    /// assert_eq!(SoundSystem::Surround51.label(Speaker::LowFrequency), Some("LFE1"));
    /// assert_eq!(SoundSystem::Stereo.label(Speaker::FrontCenter), None);
    /// ```
    #[must_use]
    pub fn label(self, speaker: Speaker) -> Option<&'static str> {
        self.row(speaker).map(|r| r.label)
    }

    /// Returns the setup that has exactly the speakers of `arrangement`, in any order.
    ///
    /// A "side" speaker is accepted for a "back" one and the reverse, unless the setup has both
    /// pairs, as 7.1 does. So both common kinds of quad are [`Quad`](Self::Quad), and WAVE's
    /// `FL FR FC LFE BL BR` is 5.1.
    ///
    /// The answer says nothing about channel order. If yours differs from
    /// [`arrangement`](Self::arrangement), find each channel there with
    /// [`index_of`](SpeakerArrangement::index_of).
    ///
    /// # Examples
    ///
    /// VST3 writes quad with side speakers and WAVE with back speakers:
    ///
    /// ```
    /// use tutti_buffers::{SoundSystem, SpeakerArrangement, Speaker::*};
    ///
    /// let vst3_quad = SpeakerArrangement::new([FrontLeft, FrontRight, SideLeft, SideRight]).unwrap();
    /// let wav_quad = SpeakerArrangement::new([FrontLeft, FrontRight, BackLeft, BackRight]).unwrap();
    /// assert_eq!(SoundSystem::from_arrangement(&vst3_quad), Some(SoundSystem::Quad));
    /// assert_eq!(SoundSystem::from_arrangement(&wav_quad), Some(SoundSystem::Quad));
    /// ```
    #[must_use]
    pub fn from_arrangement(arrangement: &SpeakerArrangement) -> Option<SoundSystem> {
        let list = arrangement.as_slice();
        Self::ALL.into_iter().find(|system| {
            let rows = system.rows();
            let mut taken = [false; MAX_CHANNELS];
            rows.len() == list.len()
                && list.iter().all(|&speaker| {
                    let at = |s: Speaker| rows.iter().position(|r| r.speaker == s);
                    let row = at(speaker).or_else(|| speaker.counterpart().and_then(at));
                    row.is_some_and(|i| !core::mem::replace(&mut taken[i], true))
                })
        })
    }
}

/// The system a bare channel count usually means: 1 mono, 2 stereo, 4 quad, 6 5.1, 8 7.1, 12 7.1.4,
/// and none at any other count. [`ChannelMap::default_for`](crate::ChannelMap::default_for) is its
/// reader.
pub(crate) fn system_for(count: ChannelCount) -> Option<SoundSystem> {
    match count.count() {
        1 => Some(SoundSystem::Mono),
        2 => Some(SoundSystem::Stereo),
        4 => Some(SoundSystem::Quad),
        6 => Some(SoundSystem::Surround51),
        8 => Some(SoundSystem::Surround71),
        12 => Some(SoundSystem::Surround714),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
