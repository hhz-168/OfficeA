import { describe, expect, test } from 'bun:test';
import { nextFontSize } from './fontSize';

describe('nextFontSize', () => {
  test('steps between presets', () => {
    expect(nextFontSize(11, 'increase')).toBe(12);
    expect(nextFontSize(12, 'decrease')).toBe(11);
    expect(nextFontSize(8, 'increase')).toBe(9);
    expect(nextFontSize(72, 'decrease')).toBe(48);
  });

  test('a size between presets steps to the nearest preset', () => {
    expect(nextFontSize(10.5, 'increase')).toBe(11);
    expect(nextFontSize(10.5, 'decrease')).toBe(10);
    expect(nextFontSize(13, 'increase')).toBe(14);
    expect(nextFontSize(13, 'decrease')).toBe(12);
  });

  test('past the ladder it steps one point, clamped to 1..400', () => {
    expect(nextFontSize(72, 'increase')).toBe(73);
    expect(nextFontSize(100, 'increase')).toBe(101);
    expect(nextFontSize(100, 'decrease')).toBe(72);
    expect(nextFontSize(400, 'increase')).toBe(400);
    expect(nextFontSize(8, 'decrease')).toBe(7);
    expect(nextFontSize(2, 'decrease')).toBe(1);
    expect(nextFontSize(1, 'decrease')).toBe(1);
    expect(nextFontSize(1, 'increase')).toBe(8);
  });

  test('honours a custom ladder and bounds', () => {
    expect(nextFontSize(10, 'increase', [10, 20], 5, 30)).toBe(20);
    expect(nextFontSize(20, 'increase', [10, 20], 5, 30)).toBe(21);
    expect(nextFontSize(10, 'decrease', [10, 20], 5, 30)).toBe(9);
    expect(nextFontSize(5, 'decrease', [10, 20], 5, 30)).toBe(5);
  });
});
