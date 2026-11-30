	.text
	.globl	stub
stub:
	movabsq	$0x1111111111111111, %rax
	addq	(%rax), %r15
	movabsq	$0x2222222222222222, %rdx
	cmpq	$1, 0x10(%rdx)
	jne	3f
	movl	0x28(%rdx), %eax
	testl	%eax, %eax
	jz	9f
	cmpl	%gs:0x48, %eax
	jne	3f
9:
	movq	0x38(%rdx), %rax
	testq	%rax, %rax
	jz	8f
	cmpq	%rax, %r15
	jne	3f
8:
	movl	0x3c0(%rdx), %eax
	testl	%eax, %eax
	jz	10f
	pushq	%rcx
	movq	%gs:0x58, %rcx
	addq	0x3c8(%rdx), %rcx
	movq	(%rcx), %rcx
	testq	%rcx, %rcx
	jz	11f
	movq	0x1478(%rcx), %rcx
	testq	%rcx, %rcx
	jz	11f
	movq	0x8(%rcx), %rcx
	testq	%rcx, %rcx
	jz	11f
	cmpl	0x348(%rcx), %eax
	popq	%rcx
	jne	3f
	jmp	10f
11:
	popq	%rcx
	jmp	3f
10:
	pushq	%rcx
	movl	$1, %eax
	movl	$3, %ecx
	lock cmpxchgq	%rcx, 0x10(%rdx)
	popq	%rcx
	jne	3f
	movq	%r15, 0x30(%rdx)
	movabsq	$0x5555555555555555, %r15
3:
	movabsq	$0x2222222222222222, %rax
	cmpb	$0, 8(%rax)
	je	1f
	pushq	%rcx
	pushq	%rsi
	movl	$1, %edx
	lock xaddq	%rdx, (%rax)
	andl	$0x1fff, %edx
	shlq	$7, %rdx
	leaq	0x1000(%rax,%rdx), %rdx
	movq	%r15, %rcx
	movabsq	$0x3333333333333333, %rsi
	subq	%rsi, %rcx
	movl	%ecx, (%rdx)
	movb	%r14b, 4(%rdx)
	movb	%bl, 5(%rdx)
	movl	%gs:0x48, %ecx
	movq	%rcx, 8(%rdx)
	cmpq	$0, 0x3c8(%rax)
	je	12f
	movq	%gs:0x58, %rcx
	addq	0x3c8(%rax), %rcx
	movq	(%rcx), %rcx
	testq	%rcx, %rcx
	jz	12f
	movq	0x1478(%rcx), %rcx
	testq	%rcx, %rcx
	jz	12f
	movq	0x8(%rcx), %rcx
	testq	%rcx, %rcx
	jz	12f
	movl	0x348(%rcx), %ecx
	movl	%ecx, 12(%rdx)
12:
	movq	(%r13), %rcx
	movq	%r14, %rsi
	shlq	$3, %rsi
	subq	%rsi, %rcx
	movq	0(%rcx), %rsi
	movq	%rsi, 16(%rdx)
	movq	8(%rcx), %rsi
	movq	%rsi, 24(%rdx)
	movq	16(%rcx), %rsi
	movq	%rsi, 32(%rdx)
	movq	24(%rcx), %rsi
	movq	%rsi, 40(%rdx)
	movq	32(%rcx), %rsi
	movq	%rsi, 48(%rdx)
	movq	40(%rcx), %rsi
	movq	%rsi, 56(%rdx)
	movq	48(%rcx), %rsi
	movq	%rsi, 64(%rdx)
	movq	56(%rcx), %rsi
	movq	%rsi, 72(%rdx)
	movq	64(%rcx), %rsi
	movq	%rsi, 80(%rdx)
	movq	72(%rcx), %rsi
	movq	%rsi, 88(%rdx)
	movq	80(%rcx), %rsi
	movq	%rsi, 96(%rdx)
	movq	88(%rcx), %rsi
	movq	%rsi, 104(%rdx)
	movq	96(%rcx), %rsi
	movq	%rsi, 112(%rdx)
	movq	104(%rcx), %rsi
	movq	%rsi, 120(%rdx)
	popq	%rsi
	popq	%rcx
1:
	movabsq	$0x4444444444444444, %rax
	jmpq	*%rax

	.globl	tramp
tramp:
	pushq	%rcx
	subq	$0x40, %rsp
	movabsq	$0x3333333333333333, %rax
	leaq	0xaad44e0(%rax), %rcx
	addq	$0x4b40, %rax
	callq	*%rax
	movabsq	$0x2222222222222222, %rdx
	movq	$0, 0x3d8(%rdx)
	cmpq	$0, 0x3e0(%rdx)
	je	5f
	movq	%gs:0x58, %rcx
	addq	0x3c8(%rdx), %rcx
	movq	(%rcx), %rcx
	testq	%rcx, %rcx
	jz	5f
	movq	0x1478(%rcx), %rcx
	testq	%rcx, %rcx
	jz	5f
	movq	0x8(%rcx), %rcx
	testq	%rcx, %rcx
	jz	5f
	movq	%rcx, 0x3d8(%rdx)
	movl	0x348(%rcx), %eax
	movl	%eax, 0x3d0(%rdx)
	movl	$0, 0x348(%rcx)
5:
	movabsq	$0x2222222222222222, %rax
	leaq	0x40(%rax), %rcx
	cmpq	$1, 0x20(%rax)
	jne	7f
	movq	0x80(%rax), %rcx
	movq	0x90(%rax), %r8
	movq	0x98(%rax), %r9
	movq	0x88(%rax), %rdx
	movq	%rcx, %xmm0
	movq	%rdx, %xmm1
	movq	%r8, %xmm2
	movq	%r9, %xmm3
7:
	movq	0xa0(%rax), %r10
	movq	%r10, 0x20(%rsp)
	movq	0xa8(%rax), %r10
	movq	%r10, 0x28(%rsp)
	movq	0xb0(%rax), %r10
	movq	%r10, 0x30(%rsp)
	movq	0xb8(%rax), %r10
	movq	%r10, 0x38(%rsp)
	callq	*0x18(%rax)
	movabsq	$0x2222222222222222, %rdx
	movq	%rax, 0x108(%rdx)
	movq	0x3d8(%rdx), %rcx
	testq	%rcx, %rcx
	jz	4f
	movl	0x3d0(%rdx), %eax
	movl	%eax, 0x348(%rcx)
4:
	movq	0x3f0(%rdx), %rax
	testq	%rax, %rax
	jz	6f
	movq	0x100(%rdx), %rcx
	callq	*%rax
	movabsq	$0x2222222222222222, %rdx
	movq	%rax, 0x3e8(%rdx)
6:
	movabsq	$0x3333333333333333, %rax
	leaq	0xaad44e0(%rax), %rcx
	addq	$0x4d9dab0, %rax
	callq	*%rax
	movabsq	$0x2222222222222222, %rdx
	movq	0x30(%rdx), %r11
	movq	$2, 0x10(%rdx)
	addq	$0x40, %rsp
	popq	%rcx
	jmpq	*%r11
