import { WebError, type Read } from "./http";

export type Document = {
  title: string;
  content: string;
  links: string[];
  finalUrl: string;
  kind: string;
  nextPage?: number;
  totalPublicRepos?: number;
  truncated?: boolean;
  readmeRetrieved?: boolean;
};

const api = "https://api.github.com";
const encode = (s: string) => encodeURIComponent(decodeURIComponent(s));
function repoSummary(r: any) {
  return {
    name: r.full_name,
    url: r.html_url,
    description: r.description?.slice(0, 160),
    language: r.language,
    stars: r.stargazers_count,
    fork: r.fork,
    archived: r.archived,
    updated: r.pushed_at?.slice(0, 10),
  };
}

export async function github(
  u: URL,
  page: number,
  read: Read,
  signal: AbortSignal,
  token?: string,
): Promise<Document | undefined> {
  if (!["github.com", "www.github.com"].includes(u.hostname)) return;
  const segments = u.pathname.split("/").filter(Boolean);
  const org = segments[0] === "orgs";
  if (org) segments.shift();
  const [owner, repo, kind, ...rest] = segments;
  if (
    !owner ||
    !/^[a-z\d-]+$/i.test(owner) ||
    /^(features|topics|search|login|explore|settings|about|marketplace|collections|trending|pricing|security)$/i.test(
      owner,
    )
  )
    return;
  async function get(path: string) {
    const response = await read(new URL(api + path), signal, token);
    return { data: JSON.parse(response.body), headers: response.headers };
  }
  if (!repo || (org && repo === "repositories")) {
    const { data: profile } = await get("/users/" + owner);
    const isOrg = profile.type === "Organization";
    const { data, headers } = await get(
      "/" +
        (isOrg ? "orgs" : "users") +
        "/" +
        owner +
        "/repos?type=public&sort=pushed&per_page=100&page=" +
        page,
    );
    if (!Array.isArray(data) || !profile.login)
      throw new WebError("Invalid GitHub profile response.");
    const repos = data.filter((r) => !r.private).map(repoSummary);
    // Keep the complete inventory at the front, before any descriptions.
    const inventory = repos.map((r) =>
      [
        r.name,
        r.language,
        r.stars + " stars",
        r.fork ? "fork" : "",
        r.archived ? "archived" : "",
        r.updated,
      ]
        .filter(Boolean)
        .join(" | "),
    );
    const descriptions = repos
      .filter((r) => r.description)
      .map((r) => r.name + ": " + r.description);
    const content = [
      "Public repositories on page " +
        page +
        ": " +
        repos.length +
        " of " +
        profile.public_repos +
        ". Use https://github.com/{owner}/{repo} with the exact names below.",
      ...inventory,
      profile.bio,
      ...descriptions,
    ]
      .filter(Boolean)
      .join("\n");
    const next =
      headers.get("link")?.includes('rel="next"') ||
      profile.public_repos > page * 100;
    return {
      kind: isOrg ? "GitHub organization" : "GitHub profile",
      title: profile.login,
      finalUrl: profile.html_url ?? u.href,
      totalPublicRepos: profile.public_repos,
      nextPage: next ? page + 1 : undefined,
      content,
      links: repos.map((r) => r.url),
    };
  }
  if (!/^[\w.-]+$/.test(repo) || repo === "." || repo === "..") return;
  const base = "/repos/" + owner + "/" + repo.replace(/\.git$/, "");
  if (
    kind &&
    !["readme", "issues", "pull", "blob", "tree", "raw"].includes(
      kind.toLowerCase(),
    )
  )
    return;
  const { data: r } = await get(base);
  if (r.private !== false)
    throw new WebError("Only public GitHub repositories are supported.");
  const links: string[] = [r.html_url];
  const doc = (kind: string, content: string, finalUrl = u.href): Document => ({
    kind,
    content,
    title: r.full_name,
    links,
    finalUrl,
  });
  if (kind === "issues" || kind === "pull") {
    if (!/^\d+$/.test(rest[0] ?? "")) return;
    const { data } = await get(
      base + (kind === "pull" ? "/pulls/" : "/issues/") + rest[0],
    );
    return doc(
      kind === "pull" ? "GitHub pull request" : "GitHub issue",
      JSON.stringify({ title: data.title, state: data.state, body: data.body }),
      data.html_url,
    );
  }
  const file = kind === "blob" || kind === "raw" || kind === "tree";
  const [ref, ...path] = rest;
  if (
    file &&
    (!ref || rest.some((p) => /^(\.|\.\.)$|[\\/]/.test(decodeURIComponent(p))))
  )
    throw new WebError("Invalid GitHub file path.");
  let data;
  try {
    ({ data } = await get(
      base +
        (file
          ? "/contents/" + path.map(encode).join("/") + "?ref=" + encode(ref!)
          : "/readme"),
    ));
  } catch (e) {
    if (!kind && e instanceof WebError && e.message === "GitHub API HTTP 404.")
      return {
        ...doc(
          "GitHub metadata only (no README)",
          JSON.stringify(repoSummary(r)),
          r.html_url,
        ),
        readmeRetrieved: false,
      };
    throw e;
  }
  if (Array.isArray(data)) {
    const entries = data.slice(0, 80);
    return {
      ...doc("GitHub directory", entries.map((x) => x.path).join("\n")),
      links: entries.map((x) => x.html_url),
      truncated: data.length > entries.length,
    };
  }
  if (data.encoding !== "base64" || !data.content)
    throw new WebError("GitHub file unavailable or too large.");
  const body = Buffer.from(data.content, "base64").toString("utf8");
  if (body.includes("\0")) throw new WebError("Binary file unsupported.");
  links.push(data.html_url);
  if (file) return doc("GitHub file", body, data.html_url);
  return {
    ...doc(
      "GitHub repository + README",
      JSON.stringify(repoSummary(r)) + "\n" + body,
      r.html_url,
    ),
    readmeRetrieved: true,
  };
}
