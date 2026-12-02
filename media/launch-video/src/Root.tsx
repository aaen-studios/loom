import React from 'react';
import { Composition } from 'remotion';
import { FPS } from './beat';
import { Launch, launchFrames } from './scenes/Launch';

/** The track, where scripts/music.calx puts it under public/. */
const MUSIC = 'music/cheese-puffs-and-caviar.mp3';

export const Root: React.FC = () => (
	<>
		<Composition id="Launch" component={Launch} width={1920} height={1080} fps={FPS} durationInFrames={launchFrames()} defaultProps={{ vertical: false, music: MUSIC, blur: true }} />
		<Composition id="Launch-Vertical" component={Launch} width={1080} height={1920} fps={FPS} durationInFrames={launchFrames()} defaultProps={{ vertical: true, music: MUSIC, blur: true }} />
	</>
);
