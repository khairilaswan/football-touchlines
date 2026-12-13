"""Validate synthetic match turns or fine-tune a local Qwen3 LoRA adapter.

No network access, downloads or career files. Training is a developer task
and requires its own installation of PyTorch, Transformers and PEFT.
"""
import argparse
import collections
import json
from pathlib import Path
import random

REACTIONS = {"open", "guarded", "steady", "upset"}


def check(row):
    messages = row["messages"]
    if [m["role"] for m in messages] != ["system", "user", "assistant"]:
        raise ValueError("unexpected speaker sequence")
    if not all(isinstance(m["content"], str) and m["content"].strip() for m in messages):
        raise ValueError("empty message")
    allowed = set(row["schema"]["properties"]["reaction"]["enum"])
    if not allowed or not allowed <= REACTIONS:
        raise ValueError("unknown reaction")
    target = json.loads(messages[-1]["content"])
    if set(target) != {"reply", "reaction"} or target["reaction"] not in allowed:
        raise ValueError("invalid output fields or reaction")
    line = target["reply"]
    if not isinstance(line, str) or not 0 < len(line.strip()) <= 180 or any(c in line for c in "<>{}\n"):
        raise ValueError("expected a single short line")
    return row


def split(path):
    rows = []
    with path.open(encoding="utf-8-sig") as source:
        for n, raw in enumerate(source, 1):
            try:
                rows.append(check(json.loads(raw)))
            except (ValueError, KeyError, TypeError) as exc:
                raise ValueError(f"Malformed example at line {n}: {exc}") from exc
    seeds = sorted({row["seed"] for row in rows})
    if len(seeds) < 2:
        raise ValueError("Generate at least two separate worlds for evaluation")
    # Keep all turns from a world on the same side of the split.
    holdout = set(seeds[-max(1, len(seeds) // 5):])
    return [r for r in rows if r["seed"] not in holdout], [r for r in rows if r["seed"] in holdout]


def train(args, training, validation):
    import torch
    from peft import LoraConfig, get_peft_model
    from transformers import AutoModelForCausalLM, AutoTokenizer

    if not args.base.is_dir() or args.output.exists():
        raise ValueError("Use a local model directory and a new output directory")
    torch.manual_seed(2026)
    random.Random(2026).shuffle(training)
    cuda = torch.cuda.is_available()
    device = "cuda" if cuda else "cpu"
    dtype = torch.bfloat16 if cuda and torch.cuda.is_bf16_supported() else torch.float32
    tok = AutoTokenizer.from_pretrained(args.base, local_files_only=True, trust_remote_code=False)
    base = AutoModelForCausalLM.from_pretrained(
        args.base, local_files_only=True, trust_remote_code=False, use_safetensors=True, torch_dtype=dtype
    )
    base.config.use_cache = False
    model = get_peft_model(base, LoraConfig(
        task_type="CAUSAL_LM", r=8, lora_alpha=16, lora_dropout=0.05, target_modules=["q_proj", "v_proj"]
    )).to(device)
    model.enable_input_require_grads()
    model.gradient_checkpointing_enable()
    params = [p for p in model.parameters() if p.requires_grad]
    optimizer = torch.optim.AdamW(params, lr=5e-5)

    def loss(row):
        turns = row["messages"]
        prompt = tok.apply_chat_template(turns[:-1], tokenize=False, add_generation_prompt=True, enable_thinking=False)
        context = tok.encode(prompt, add_special_tokens=False)
        answer = tok.encode(turns[-1]["content"], add_special_tokens=False) + [tok.eos_token_id]
        if len(context) + len(answer) > 2048:
            raise ValueError("Example exceeds the compact model window")
        # Mask the game context and manager's words. Learn only the reply.
        ids = torch.tensor([context + answer], device=device)
        labels = torch.tensor([[-100] * len(context) + answer], device=device)
        return model(input_ids=ids, labels=labels).loss

    @torch.no_grad()
    def evaluate():
        model.eval()
        return sum(float(loss(row)) for row in validation) / len(validation)

    before = evaluate()
    model.train()
    for start in range(0, len(training), 8):
        batch = training[start:start + 8]
        optimizer.zero_grad(set_to_none=True)
        for row in batch:
            (loss(row) / len(batch)).backward()
        torch.nn.utils.clip_grad_norm_(params, 1.0, error_if_nonfinite=True)
        optimizer.step()
    after = evaluate()
    print(f"Held-out mean reply loss before {before:.4f}, after {after:.4f}")
    if not after < before:
        raise RuntimeError("No held-out improvement. No adapter written.")
    model.save_pretrained(args.output, safe_serialization=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("examples", type=Path)
    parser.add_argument("--base", type=Path, help="Local Qwen3 1.7B or 4B Transformers directory")
    parser.add_argument("--output", type=Path, help="New directory for the adapter")
    args = parser.parse_args()
    if bool(args.base) != bool(args.output):
        parser.error("Use both --base and --output to train, or neither to validate")
    training, validation = split(args.examples)
    for name, group in [("Training", training), ("Held out", validation)]:
        print(name, len(group), dict(collections.Counter(r["role"]["kind"] for r in group)))
    if args.base:
        train(args, training, validation)


if __name__ == "__main__":
    main()
