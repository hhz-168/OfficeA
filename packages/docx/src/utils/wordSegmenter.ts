export interface WordSegment {
  segment: string;
  index: number;
  isWordLike: boolean;
}

type WordSegmenter = {
  segment(text: string): Iterable<{ segment: string; index: number; isWordLike?: boolean }>;
};

let cached: WordSegmenter | null | undefined;

function segmenter(): WordSegmenter | null {
  if (cached !== undefined) return cached;
  const ctor = (Intl as unknown as {
    Segmenter?: new (locales: undefined, options: { granularity: 'word' }) => WordSegmenter;
  }).Segmenter;
  cached = typeof ctor === 'function' ? new ctor(undefined, { granularity: 'word' }) : null;
  return cached;
}

export function wordSegments(text: string): WordSegment[] | null {
  const instance = segmenter();
  if (!instance) return null;
  return [...instance.segment(text)].map((part) => ({
    segment: part.segment,
    index: part.index,
    isWordLike: part.isWordLike === true,
  }));
}

export function wordSegmentAt(text: string, position: number): WordSegment | null {
  const segments = wordSegments(text);
  if (!segments) return null;
  return segments.find((part) => position >= part.index && position < part.index + part.segment.length) ?? null;
}

export function segmentedWordStop(text: string, offset: number, direction: 'forward' | 'backward'): number | null {
  const segments = wordSegments(text);
  if (!segments) return null;
  const stops = segments.filter((part) => part.isWordLike).map((part) => part.index);
  if (direction === 'forward') {
    return stops.find((stop) => stop > offset) ?? text.length;
  }
  const before = stops.filter((stop) => stop < offset);
  return before.length ? before[before.length - 1]! : 0;
}
