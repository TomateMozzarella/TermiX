export type RegexRequest = {
  query: string;
  replacement: string;
  caseSensitive: boolean;
  wordSeparators: string | null;
  documents: {id: string; text: string}[];
};

export type RegexMatch = {offset: number; length: number; replacement: string};
export type RegexResult = {
  matches: Record<string, RegexMatch[]>;
  error?: "invalid" | "large";
};

function expandReplacement(template: string, match: RegExpMatchArray): string {
  return template.replace(/\$([$&]|\d{1,2}|<[^>]+>)/g, (raw, token: string) => {
    if (token === "$") return "$";
    if (token === "&") return match[0];
    if (token.startsWith("<")) return match.groups ? match.groups[token.slice(1, -1)] ?? "" : raw;
    const index = Number(token);
    if (index > 0 && index < match.length) return match[index] ?? "";
    const first = Number(token[0]);
    return token.length === 2 && first > 0 && first < match.length
      ? (match[first] ?? "") + token[1]
      : raw;
  });
}

self.onmessage = ({data}: MessageEvent<RegexRequest>) => {
  let pattern: RegExp;
  try {
    pattern = new RegExp(data.query, data.caseSensitive ? "gm" : "gim");
  } catch {
    self.postMessage({matches: {}, error: "invalid"} satisfies RegexResult);
    return;
  }
  const isBoundary = (character?: string) =>
    character === undefined || /\s/.test(character) || !!data.wordSeparators?.includes(character);
  const matches: Record<string, RegexMatch[]> = Object.create(null);
  let replacementSize = 0;
  for (const {id, text} of data.documents) {
    const found: RegexMatch[] = matches[id] = [];
    for (const match of text.matchAll(pattern)) {
      const offset = match.index;
      const length = match[0].length;
      if (data.wordSeparators !== null &&
        !(isBoundary(text[offset - 1]) && isBoundary(text[offset + length]))) continue;
      const replacement = expandReplacement(data.replacement, match);
      replacementSize += replacement.length;
      if (replacementSize > 16 * 1024 * 1024) {
        self.postMessage({matches: {}, error: "large"} satisfies RegexResult);
        return;
      }
      found.push({offset, length, replacement});
      if (found.length > 10_000) break;
    }
  }
  self.postMessage({matches} satisfies RegexResult);
};
