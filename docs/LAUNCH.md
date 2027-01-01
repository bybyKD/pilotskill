# PilotSkill launch kit

PilotSkill is an automatic skill picker for Codex. It recommends relevant local skills with reasons, can install reviewed skill packs and offers optional integration. It does not guarantee that an agent follows a recommendation.

## Before sharing

- Verify the [one-line installer](install.sh) and [latest beta](https://github.com/bybyKD/pilotskill/releases/tag/v0.1.0-beta.4).
- Check the [README](../README.md), [website](https://bybykd.github.io/pilotskill/) and [demo](demo-tour.gif).
- Upload [the social preview](social-preview.png) in GitHub repository Settings → Social preview. The image is 1280 × 640 and under 1 MB.
- Check repository About, topics and homepage. Suggested search terms include automatic skill picker, Codex skill orchestrator and agent skills.
- Pin a welcome discussion using the draft in [launch posts](launch-posts.md). Review every post before publishing.

## Seven-day plan

| Day | Action |
| --- | --- |
| 1 | Review the README and install on a clean supported machine. Share the demo with two or three developers who use Codex skills. Ask where they get stuck. |
| 2 | Fix the largest onboarding problem. Publish the welcome discussion and invite specific feedback. |
| 3 | Share the demo and a short explanation on one social channel you already use. |
| 4 | Answer questions. Share in one relevant community only if its rules allow self-promotion. |
| 5 | Publish a short technical note about local routing and the limits of the live test. |
| 6 | Review feedback and file actionable issues. Consider an appropriate awesome list after checking its contribution rules. |
| 7 | Review GitHub Insights → Traffic, release downloads and feedback. Improve the onboarding based on what people actually encountered. |

## Measure the right things

GitHub Traffic shows recent visitors, clones and referring sites. Release asset download counts can help assess interest. These signals do not establish active use. Ask for voluntary feedback about successful installs and repeat use. Keep a dated record of the numbers and avoid adding tracking to the CLI without a clear privacy review.

## Rebuild the demo

The animation uses real CLI output against a temporary synthetic catalog. It never reads your installed skills. With Pillow and a built binary available, run

```sh
cargo build --locked
python3 scripts/render-product-demo.py --binary target/debug/pilotskill
```

The static frame is available as [demo-tour-still.png](demo-tour-still.png). The social artwork can be regenerated with `scripts/render-launch.py`. Review regenerated assets before publishing.
