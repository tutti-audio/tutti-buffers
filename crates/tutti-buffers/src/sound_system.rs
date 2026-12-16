//! [`SoundSystem`], the named standard speaker systems and where BS.2051 puts their loudspeakers.

use crate::{ChannelCount, MAX_CHANNELS, Speaker, SpeakerArrangement};
use Speaker::{
    BackLeft, BackRight, FrontCenter, FrontLeft, FrontRight, LowFrequency, SideLeft, SideRight,
    TopBackLeft, TopBackRight, TopFrontLeft, TopFrontRight,
};
use tutti_units::{Azimuth, Direction, Elevation};

/// A standard speaker configuration such as stereo, 5.1 or 7.1.4, with its channels in this
/// crate's fixed order.
///
/// The term is ITU-R BS.2051's: a *sound system* is one of the recommendation's loudspeaker
/// configurations (systems A to J, written `upper+middle+bottom` as in 4+7+0), and its Table 1
/// gives each loudspeaker's label and nominal angles. A *bed* is a fixed set of channels like
/// this one, as opposed to individually placed sound objects.
///
/// # Positions
///
/// A [`Speaker`] names a role, and BS.2051 names a loudspeaker by its nominal
/// angle, so one `Speaker` is two loudspeakers: **`SideLeft` is M+110 in the
/// 5.x beds and M+090 in the 7.x beds, where `BackLeft` is M+135.** The
/// position of a speaker is therefore read per bed: [`direction`](Self::direction)
/// and [`label`](Self::label) answer from the one table in this module, each row
/// naming its BS.2051 label (`M` the middle layer at 0 degrees of elevation, `U`
/// the upper at +30, `B` the bottom at -30; the number is the azimuth, positive to
/// the left). Angles are the nominal positions in ITU-R BS.2051-3 (Table 1); the tolerances
/// that standard allows for a real room (its Tables 3 to 12) are not represented here.
///
/// | SoundSystem | BS.2051 |
/// |---|---|
/// | `Stereo` | system A (0+2+0) |
/// | `Surround50`, `Surround51` | system B (0+5+0) |
/// | `Surround512` | system C (2+5+0) |
/// | `Surround514` | system D (4+5+0) |
/// | `Surround70`, `Surround71` | system I (0+7+0) |
/// | `Surround714` | system J (4+7+0) |
/// | `Mono`, `Quad`, `Surround712` | none: this crate's convention |
///
/// The 5.0 and 7.0 beds are 5.1 and 7.1 without the LFE. The convention for the
/// three that BS.2051 has no system for: mono at 0 degrees, quad at 45 and 135
/// degrees either side, and 7.1.2 as system J without its top back pair (U±135),
/// keeping the top front pair (U±045).
///
/// ```
/// use tutti_buffers::{SoundSystem, Speaker};
///
/// assert_eq!(SoundSystem::Surround51.label(Speaker::SideLeft), Some("M+110"));
/// assert_eq!(SoundSystem::Surround71.label(Speaker::SideLeft), Some("M+090"));
/// assert_eq!(SoundSystem::Surround71.label(Speaker::BackLeft), Some("M+135"));
/// assert_eq!(SoundSystem::Surround71.direction(Speaker::LowFrequency), None);
/// ```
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
    /// Every bed, narrowest first.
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

    /// Returns the speakers of the system in channel order.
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

    /// The channel count.
    #[must_use]
    pub fn channels(self) -> ChannelCount {
        ChannelCount::clamped(self.rows().len())
    }

    /// Returns the direction of `speaker` from the listener in this system, or `None` for the
    /// LFE (it has no position) or a speaker the system does not have.
    ///
    /// [`Quad`](Self::Quad) uses `BackLeft` and `BackRight`, so asking it about `SideLeft`
    /// returns `None`; call [`from_arrangement`](Self::from_arrangement) first if your list uses
    /// the side names.
    #[must_use]
    pub fn direction(self, speaker: Speaker) -> Option<Direction> {
        self.row(speaker)?.direction
    }

    /// The BS.2051 label of `speaker` in this system (`M+110`, `U-045`; `LFE1` for
    /// the LFE), or `None` for a speaker the system does not have.
    ///
    /// [`Mono`](Self::Mono), [`Quad`](Self::Quad) and
    /// [`Surround712`](Self::Surround712) are not BS.2051 systems: their labels
    /// name the nominal angle this crate's convention gives the speaker.
    #[must_use]
    pub fn label(self, speaker: Speaker) -> Option<&'static str> {
        self.row(speaker).map(|r| r.label)
    }

    /// Returns the system whose speakers `arrangement` has, in any order, or `None`. VST3's quad
    /// (`FL FR SL SR`) and WAVE's quad (`FL FR BL BR`) are both [`Quad`](Self::Quad).
    ///
    /// Matches the speaker set, whatever the order: each channel of the
    /// arrangement must be one row of the system, one to one. A channel that is the
    /// [counterpart](Speaker::counterpart) of a row (a side for a back, a back
    /// for a side) stands for it only when it is not itself a row of the system, so
    /// VST3's and AU's `FL FR SL SR` and WAVE's `FL FR BL BR` are both
    /// [`Quad`](Self::Quad), WAVE's `FL FR FC LFE BL BR` is 5.1, and WAVE's
    /// 7.1 (`FL FR FC LFE BL BR SL SR`, the other order) is
    /// [`Surround71`](Self::Surround71). In the 7.x systems both pairs are rows, so
    /// a back is never taken for a side.
    ///
    /// The answer says nothing of the channel order: the system's own order is
    /// [`arrangement`](Self::arrangement), and what is derived from a system
    /// ([`direction`](Self::direction)) follows it. A consumer holding another order maps
    /// each channel through [`index_of`](SpeakerArrangement::index_of) on the system's
    /// arrangement.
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

/// The system a bare channel count usually means: 1 mono, 2 stereo, 4 quad, 6 5.1, 8 7.1,
/// 12 7.1.4, and none at any other count. [`ChannelMap::default_for`](crate::ChannelMap::default_for)
/// is its reader.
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
