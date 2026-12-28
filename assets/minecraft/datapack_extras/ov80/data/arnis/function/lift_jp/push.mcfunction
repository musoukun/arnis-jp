# A button: floor 1, 2, ... asks for that floor. Floor 0 is the "open" button in the car.
data remove entity @s interaction
playsound minecraft:block.wooden_button.click_on block @a ~ ~ ~ 0.6 1.4
scoreboard players operation #l_id arnis = @s arnis.lift
scoreboard players operation #l_f arnis = @s arnis.lift_f
execute as @e[type=item_display,tag=arnis.lift_car] if score @s arnis.lift = #l_id arnis at @s run function arnis:lift_jp/ask
