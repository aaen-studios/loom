// The music's clock. Everything in the video is placed in beats, not seconds, so the cut follows the
// track: change the tempo or the first downbeat here and every scene moves with it.
//
// The numbers are measured by scripts/beats.calx from "Cheese Puffs and Caviar" (LICENCES.md):
// a beat every 0.58816 s, the track's beat k at 0.62348 + k × 0.58816 s, and bars starting on
// k = 1, 5, 9… Its drums come in with a snare on beat 56 and the groove on 57 (34.149 s), stop
// for a moment at 52.26 s and come back with one hit on beat 89 (52.97 s).

export const FPS = 30;

export interface Track {
	/** Beats a minute. */
	bpm: number;
	/** Seconds from the file's start to the video's beat 0. */
	start: number;
	/** Seconds into the file where the video's audio starts, on a whole frame. */
	from: number;
}

/**
 * The video starts on the track's beat 45, three bars before the groove. So in the video's beats
 * the snare that brings the drums in is 11, the groove 12, the drums stop at 42.79 and the hit is 44.
 */
export const TRACK: Track = { bpm: 60 / 0.58816, start: 0.62348 + 45 * 0.58816, from: 812 / FPS };

/** Seconds a beat lasts. */
export const beatSeconds = (tr: Track = TRACK) => 60 / tr.bpm;

/**
 * How many frames the picture runs ahead of the sound. A frame shows what's true as it starts, so
 * without this a hit that lands inside a frame shows on the next one, up to a frame late, and a
 * flash that comes after its drum looks out of time. With it the flash is on the frame its hit is
 * in, at most a frame early, which eyes and ears take as together.
 */
export const LEAD = 1;

/** The frame a beat shows on, counting from the video's first downbeat (beat 0). */
export const frameOf = (beat: number, tr: Track = TRACK) => Math.ceil((tr.start - tr.from + beat * beatSeconds(tr)) * FPS) - LEAD;

/** The beat a frame shows, as a fraction. */
export const beatAt = (frame: number, tr: Track = TRACK) => ((frame + LEAD) / FPS - (tr.start - tr.from)) / beatSeconds(tr);
