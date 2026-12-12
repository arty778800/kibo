// v0.8.8: there is no research switch. A request goes down the research path (more
// searching, a sourced brief) when its words ask for it; everything else is the fast path.

export function wantsResearch(text: string): boolean {
  return /research|look into|deep dive/i.test(text);
}
