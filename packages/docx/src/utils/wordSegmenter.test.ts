import { describe, expect, test } from 'bun:test';
import { findWordBoundaries, wordBoundaryOffset } from './textSelection';

describe('Chinese word boundaries', () => {
  const text = '這是中文段落，用來測試選取';

  test('double-click selects one segmented word, not the whole run', () => {
    expect(findWordBoundaries(text, 2)).toEqual([2, 4]);
    expect(findWordBoundaries(text, 5)).toEqual([4, 6]);
    expect(findWordBoundaries(text, 8)).toEqual([7, 9]);
  });

  test('word navigation stops at segmented word starts', () => {
    expect(wordBoundaryOffset(text, 0, 'forward')).toBe(2);
    expect(wordBoundaryOffset(text, 2, 'forward')).toBe(4);
    expect(wordBoundaryOffset(text, 6, 'forward')).toBe(7);
    expect(wordBoundaryOffset(text, 7, 'backward')).toBe(4);
    expect(wordBoundaryOffset(text, 3, 'backward')).toBe(2);
    expect(wordBoundaryOffset(text, 0, 'backward')).toBe(0);
    expect(wordBoundaryOffset(text, text.length, 'forward')).toBe(text.length);
  });

  test('English words and punctuation keep working', () => {
    const english = 'alpha bravo, charlie';
    expect(findWordBoundaries(english, 1)).toEqual([0, 5]);
    expect(findWordBoundaries(english, 11)).toEqual([11, 12]);
    expect(wordBoundaryOffset(english, 0, 'forward')).toBe(6);
    expect(wordBoundaryOffset(english, 6, 'forward')).toBe(13);
    expect(wordBoundaryOffset(english, 13, 'backward')).toBe(6);
  });

  test('mixed CJK and Latin', () => {
    const mixed = '測試 IME 組字';
    expect(findWordBoundaries(mixed, 3)).toEqual([3, 6]);
    expect(wordBoundaryOffset(mixed, 0, 'forward')).toBe(3);
    expect(wordBoundaryOffset(mixed, 3, 'forward')).toBe(7);
  });
});
