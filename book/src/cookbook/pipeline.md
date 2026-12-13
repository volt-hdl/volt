# Pipelines

<div class="chapter-goal">

Split a long combinational path into stages with a `pipeline` block, and let `Delayed<T, N>` catch values that arrive in different cycles. The recipe uses a FIR filter as the example.

</div>

> **This chapter is planned.** It will be written after feedback on the Tour and the counter chapter. Until then, these show the same topic:
>
> - [examples/fir_filter.volt](https://github.com/volt-hdl/volt/blob/main/examples/fir_filter.volt)
> - [ADR-0038: pipeline syntax](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0038-pipeline-sozdizimi.md)
> - [ADR-0037: latency types](https://github.com/volt-hdl/volt/blob/main/docs/adr/ADR-0037-l1-zamanlama.md)

A value that crosses a stage boundary needs an explicit scalar type:
`bool`, `uN`, `iN` or `bits<K>`. The compiler gives it a stage register
of that type, whose reset, bubble and flush value is zero (`false` for a
`bool`).
