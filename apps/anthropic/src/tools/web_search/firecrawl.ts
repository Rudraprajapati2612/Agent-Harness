import z from "zod";
const BASE_URL= "https://api.firecrawl.dev/v2";

interface FirecrawlResponse<T>{
    success :boolean,
    data : T,
    error? :string
}

interface searchResult{
    url : string
    title? : string,
    description ? : string,
    markdown? : string
}

interface scrapeResult {
  markdown?: string;
  metadata?: {
    title?: string;
    sourceURL?: string;
  };
}

async function Request<T>(endpoint : string, body : Record<string,unknown>):Promise<T>{
     const apiKey = process.env.FIRECRAWL_API_KEY;

  if (!apiKey) {
    throw new Error("FIRECRAWL_API_KEY is missing");
  }

   const response = await fetch(`${BASE_URL}/${endpoint}`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${apiKey}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(30_000),
  });

  if(!response.ok){
    const errorText = await response.text()
    throw new Error(`Firecrawl HTTP error: ${response.status}  -  ${errorText}`);
  }

  const result = await response.json() as FirecrawlResponse<T>;
  if (!result.success) {
    throw new Error(result.error || "Firecrawl request failed");
  }

  return result.data
}


export async function searchWeb(query : string, limit = 5){
    const data = await Request<{web? : searchResult[]}>(
        "search",{
            query,
            limit,
            sources  : ["web"]
        }
    )

    return data.web ?? [] ;
}

export async function scrapeWeb(url: string) {
  return Request<scrapeResult>("scrape", {
    url,
    formats: ["markdown"],
    onlyMainContent: true,
  });
}

