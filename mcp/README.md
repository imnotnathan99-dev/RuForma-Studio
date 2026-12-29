# RuForma Studio MCP server

Lets ChatGPT, Claude, Gemini or any other AI that speaks MCP see and build in the project you have open in RuForma Studio. It runs on your own Cloudflare account.

```
Your AI  ->  your Worker (/mcp/<key>)  <-  RuForma Studio, on your computer
```

RuForma Studio connects out to the Worker, so nothing on your computer is opened to the internet.

## Set it up

You need a free [Cloudflare](https://dash.cloudflare.com/sign-up) account. This works from a phone, and adds the bindings for you:

1. In the Cloudflare dashboard, open **Workers & Pages**, choose **Create**, then import a repository from GitHub.
2. Pick this repository. Keep the name `real-mcp` and leave the build settings as they are. The deploy command should be `npx wrangler deploy`.
3. Deploy. Later pushes to `main` update it.

Pasting the code into the dashboard editor doesn't work, because that leaves out the bindings.

From a computer with [Node.js](https://nodejs.org) 22 or newer, you can use `cd mcp && npm install && npx wrangler login && npm run deploy` instead.

Either way you get an address like `real-mcp.yourname.workers.dev`. Opening it should show the RuForma Studio website, which is in the `site` folder. Then:

1. In RuForma Studio, choose **View > Connect an AI**, press **Disconnect** if it is online, and put that address under **Server**.
2. Press **Copy link**. This also turns the connection on.
3. Add the link to the AI you use. The same link works for all of them, and there is no sign-in, so choose no authentication if you're asked.
4. RuForma Studio shows a notification when an AI wants to connect. Press **Approve** or **Cancel**. Nothing the AI asks for runs before you approve it.

| AI | Where to add the link |
|---|---|
| ChatGPT | On chatgpt.com, open **Settings > Apps** (called **Connectors** in some versions). Turn on **Developer mode** under **Advanced settings**, then create an app with the link. Which plans can use tools that make changes varies, so check yours |
| Claude | On claude.ai, open **Settings > Connectors** and choose **Add custom connector** |
| Gemini | On gemini.google.com, open **Connected Apps** in the settings and choose **Add a custom app**. Google limits this to some accounts and countries |

Add it on the website first. On a phone, open the website in your browser and ask for the desktop site if you can't find the setting. These menus change often.

For command line tools:

```
claude mcp add --transport http real <link>
gemini mcp add --transport http real <link>
```

Then ask for something, such as "build a small house in RuForma Studio and check how it looks" or "add a blue torch flame in RuForma Studio".

## Tools

| Tool | What it does |
|---|---|
| `get_scene` | Lists the objects with their position, size, color and modifiers |
| `roblox_car` | The Luau code that makes a finished car drive in Roblox, with springs, steering and doors that open |
| `python` | Blender-style Python for detailed models of hundreds of parts, with shaping tools for skins, sheet metal, pipes, cuts, and panels, seams, bolts and letters on curved surfaces. You watch it grow part by part, and the AI can change its last script instead of sending it again |
| `how_to` | How a skilled modeler builds vehicles, buildings, creatures, props, furniture, nature and aircraft. Techniques, no ready-made models |
| `list_skills`, `read_skill` | Discover and read task workflows for vehicle realism, Roblox export and VFX, even while the app is disconnected |
| `proportions` | Real measurements, and what is too long, too high or in the wrong place on the model |
| `blueprint` | Drawings to scale from the side, front, back side and top |
| `build` | Up to 200 steps at once: meshes, sculpting with blended colors and fur, bodies, tracks, textures, effects, animation and lighting. Answers with a picture and a list of floating parts and holes. One call is one undo |
| `script` | Runs a short program that makes up to 5000 steps. It can only build: no files, no internet, and it is stopped if it runs too long |
| `check_model` | Finds floating groups and nearest gaps, reports open and non-manifold edges, winding, inverted islands and per-object triangles; warns about budgets and possible excessive offsets on attached details |
| `look_around` | Pictures from several sides, or from any spot, without moving your view |
| `screenshot` | A picture of the 3D view, at any moment of an animation or effect |
| `find_sounds`, `sound` | Finds real recordings, layers them into a sound effect and puts it into the animation |
| `record_video` | Films the scene with sound, for you to save, and shows the AI moments from it |
| `add_reference`, `see_reference` | Pins a picture or video in the studio and looks at it. Files from the internet are fetched by the Worker, not by your device |
| `library` | Lists the ready-made textures, sounds, effects and motions |
| `undo`, `redo` | Steps back and forward |

The AI can't open, save or export files on your computer through this.

## Keep the link private

The link contains a random key, and anyone who has it can see and change your open project while RuForma Studio is connected. If it gets out, press **New link** in RuForma Studio and update the connector.

RuForma Studio remembers the AIs you approve, by the name they give, until you remove them or make a new link. The name is only what the AI says it is, so keep the link itself private.

## Work on it

Run `npm ci` inside `mcp/` first. `npm run build` discovers skills, checks TypeScript and bundles the Worker with a dry-run deployment. It does not publish. `npm run dev` runs it at `localhost:8787`, which RuForma Studio also accepts as an address. With that running, `npm test` checks the protocol. `npm run test:skills` checks discovery independently, and `npm run check` checks types.

Add workflows as `skills/<name>/SKILL.md` at the repository root, using YAML frontmatter with a matching lowercase name and a single-line description. Run `npm run skills` to regenerate `src/skills.generated.ts`. Development and deployment also regenerate through the Wrangler build hook. Cloudflare Workers have no host filesystem: skills become available after rebuilding/redeploying, rather than by reading disk on each request. `how_to` remains the general modeling fallback.

Surface helpers reject missed projection rays instead of extending nearby geometry. Seam edges and trim cross sections are reprojected in batches. Details created on a single host retain it as their parent, preserving world placement. `real.snap_to_surface(part, host_or_surface, [u,v], side, align=True, offset=0)` aligns local Z to the host normal and places the rigid support plane against the surface; inspect wide rigid parts against curved hosts. Make a new `real.on(...)` after changing host geometry.

QA reports use 10,000 and 990 triangles as project targets, not universal Roblox limits. Floating gaps use full triangle features when time permits; `gap_estimated` identifies interrupted searches. Surface-offset warnings sample details named trim, seam, panel, badge or plate with an attached host. Intentional thickness or offsets can trigger a warning; inspect the result. Normal recalculation repairs winding but cannot guarantee manifold output for arbitrary boolean inputs.
