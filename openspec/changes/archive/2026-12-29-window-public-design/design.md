# Design

## Context

The existing VitePress app extends the default theme with a framework portrait, authored guides, local search and a static export. Round 7 H combines G’s web layout with I’s palettes and dot drawing. Its final mark and heavier lettering have explicit facing radii and x-height alignment. The separate root README also carries a machine-read release marker.

## Goals / Non-Goals

Match the selected landing, guide, typography, motion and identity on desktop and phone. Preserve useful content, accessibility, navigation, installation, setup and support boundaries. No demo runtime, new documentation platform or automatic deployment.

## Decisions

- Adapt the theme and authored content in place. Embedding the review bundle would duplicate routes, publish synthetic switches and lose search and static reference output.
- Use the final vector geometry, licensed local fonts and the H branch of the animation. A flattened hero screenshot cannot carry its small-screen composition, text alternatives or reduced-motion behavior.
- Keep the Markdown reading order useful outside VitePress. Preserve the established guide destinations and headings while arranging the opening material around the existing joint reply example.

## Risks / Trade-offs

- Animated graphics can spend work in background tabs or cause layout movement. Reserve space, keep decoration out of interaction paths, and stop work in hidden and reduced-motion states.
- A custom theme can break narrow navigation, focus or local search. Compare the production build with H and navigate it from both mouse and keyboard.
- A short README could hide essential setup and safety detail. Preserve those instructions and validate all links and the release marker.

## Seam ownership

VitePress owns search, route resolution, document output and theme choice. Theme components own art, layout and their own animation lifetimes. The existing docs sources own product facts. The repository README remains independent of the public build.

## Operational surface

The existing docs toolchain builds static files and the release workflow remains the only publisher. Check a loopback preview locally. The site adds no service, secret, connection requirement, runner or executable target.
