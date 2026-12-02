import { Config } from '@remotion/cli/config';

Config.setVideoImageFormat('png');
Config.setOverwriteOutput(true);
// The look comes from design/tokens.toml, read as text and parsed in src/tokens.ts, so the
// video never keeps its own copy of loom's colours.
Config.overrideWebpackConfig((config) => ({
	...config,
	module: {
		...config.module,
		rules: [...(config.module?.rules ?? []), { test: /\.toml$/, type: 'asset/source' }],
	},
}));
