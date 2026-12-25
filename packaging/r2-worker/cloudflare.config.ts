export default {
  name: "atrium-tvos-repo-guard",
  main: "src/index.ts",
  compatibility_date: "2026-12-01",
  r2_buckets: [
    {
      binding: "REPO_BUCKET",
      bucket_name: "atrium-tvos-repo",
    },
  ],
  vars: {
    GITHUB_RELEASE_BASE:
      "https://github.com/sadaanis/atrium-tvos/releases/download",
    R2_CIRCUIT_OPEN: "false",
    MAX_OBJECT_BYTES: "262144000",
    MAX_ISOLATE_READS_PER_MIN: "5000",
  },
};
