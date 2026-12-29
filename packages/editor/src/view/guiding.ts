/** Lines over what a camera sees that help to place things. They are in no film. */
export type Guiding = {
  on: boolean;
  thirds: boolean;
  middle: boolean;
  safe: boolean;
  /** What of it would be left in pictures of these ratios, width by height. Two at most. */
  frames: string[];
};
export const GUIDES: Guiding = { on: false, thirds: true, middle: false, safe: false, frames: [] };
