export function symbolicPermissions(mode: number): string {
  const special = [
    {bit: 0o4000, set: "s", unset: "S"},
    {bit: 0o2000, set: "s", unset: "S"},
    {bit: 0o1000, set: "t", unset: "T"},
  ];
  return special.map(({bit, set, unset}, index) => {
    const permissions = (mode >> (6 - index * 3)) & 7;
    const execute = permissions & 1;
    return (permissions & 4 ? "r" : "-") + (permissions & 2 ? "w" : "-") +
      (mode & bit ? execute ? set : unset : execute ? "x" : "-");
  }).join("");
}
