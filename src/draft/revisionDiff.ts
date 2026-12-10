export interface DiffSegment {
  kind: 'same' | 'added' | 'removed';
  text: string;
}

function tokens(value: string): string[] {
  return value.split(/(\s+)/).filter(Boolean);
}

export function revisionDiff(before: string, after: string): DiffSegment[] {
  const left = tokens(before);
  const right = tokens(after);
  if (left.length * right.length > 90_000) {
    return [
      ...(before ? [{ kind: 'removed' as const, text: before }] : []),
      ...(after ? [{ kind: 'added' as const, text: after }] : []),
    ];
  }
  const lengths = Array.from({ length: left.length + 1 }, () => new Uint16Array(right.length + 1));
  for (let i = left.length - 1; i >= 0; i -= 1) {
    for (let j = right.length - 1; j >= 0; j -= 1) {
      lengths[i][j] = left[i] === right[j]
        ? lengths[i + 1][j + 1] + 1
        : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
    }
  }
  const result: DiffSegment[] = [];
  const append = (kind: DiffSegment['kind'], text: string) => {
    const previous = result[result.length - 1];
    if (previous?.kind === kind) previous.text += text;
    else result.push({ kind, text });
  };
  let i = 0;
  let j = 0;
  while (i < left.length || j < right.length) {
    if (i < left.length && j < right.length && left[i] === right[j]) {
      append('same', left[i]);
      i += 1;
      j += 1;
    } else if (j < right.length && (i === left.length || lengths[i][j + 1] >= lengths[i + 1][j])) {
      append('added', right[j]);
      j += 1;
    } else {
      append('removed', left[i]);
      i += 1;
    }
  }
  return result;
}

export function proposedRevisionDiff(before: string, after: string): DiffSegment[] {
  const visible = revisionDiff(before, after).filter((segment) => segment.kind !== 'removed');
  const result: DiffSegment[] = [];
  visible.forEach((segment, index) => {
    const previous = result[result.length - 1];
    const bridge = segment.kind === 'same' && /^\s+$/.test(segment.text)
      && previous?.kind === 'added' && visible[index + 1]?.kind === 'added';
    const kind = bridge ? 'added' : segment.kind;
    if (previous?.kind === kind) previous.text += segment.text;
    else result.push({ kind, text: segment.text });
  });
  return result;
}
