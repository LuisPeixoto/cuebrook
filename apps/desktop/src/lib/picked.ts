/** The passages that were chosen in the editor, for the page of export. They are forgotten when the app closes. */
let picked: { layer: string; ids: string[] } | null = null;

export const setPicked = (layer: string, ids: string[]) => {
  picked = ids.length ? { layer, ids } : null;
};
export const readPicked = () => picked;
