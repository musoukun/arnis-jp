# The clock skips to just before the green ends that holds these walkers up. From there it runs
# as ever: amber, all red, then the walkers' green. Cars and walkers read the same clock.
data remove entity @s interaction
playsound minecraft:block.wooden_button.click_on block @a ~ ~ ~ 1 1
scoreboard players set #jp_took arnis 0
execute if entity @s[tag=arnis.jp_push_a] if score #tl arnis matches 0..218 run scoreboard players set #jp_took arnis 219
execute if entity @s[tag=arnis.jp_push_b] if score #tl arnis matches 340..558 run scoreboard players set #jp_took arnis 559
execute if score #jp_took arnis matches 1.. run scoreboard players operation #tl arnis = #jp_took arnis
execute if score #jp_took arnis matches 1.. run title @a[distance=..8] actionbar "おまちください"
